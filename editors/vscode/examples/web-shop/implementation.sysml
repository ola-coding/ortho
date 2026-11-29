// Implementation view: the software, as modules and their dependencies.
//
// Serverless on AWS, in three layers, as the cloud's own service models have
// them. The applications are the shop's own code. The platform is the services
// that code runs on and calls, which AWS runs and scales. The infrastructure is
// where files are kept, and the network that brings them to the customer.
//
// The storefront is a single-page app, its files kept in S3 and served through
// CloudFront, so it stands on the infrastructure with no platform between. It
// calls the back end through API Gateway. Each part of the back end is a few
// Lambda functions with a DynamoDB table of their own, and they tell each other
// what happened through EventBridge rather than call each other. There is no
// hardware of the shop's own, so there is no physical or deployment view: AWS
// decides which computer runs what.

package Apis {
    doc /* What the applications offer each other, and what crosses. A module
         * that offers an API declares a port of that type; one that needs it
         * declares the same type conjugated, `~OrderApi`. Events are published
         * on EventBridge, so their port defs are topics, with a publisher at
         * one end and subscribers at the other. */
    private import ScalarValues::*;

    // What crosses. process.sysml sends the same items.
    item def Query {
        attribute text : String;
    }
    item def ProductList;
    item def Cart;
    item def Order;
    item def PaymentRequest {
        attribute amount : Real;
        attribute currency : String;
    }
    item def PaymentResult {
        attribute authorised : Boolean;
    }
    item def OrderPlaced;
    item def OrderShipped;

    // --- called, through API Gateway --------------------------------
    port def CatalogueApi {
        in item query : Query;
        out item products : ProductList;
    }

    port def OrderApi {
        in item cart : Cart;
        out item order : Order;
    }

    port def PaymentApi {
        in item request : PaymentRequest;
        out item result : PaymentResult;
    }

    // --- the payment provider's own API, called over the internet --
    port def ProviderApi {
        in item request : PaymentRequest;
        out item result : PaymentResult;
    }

    // --- published and subscribed, on EventBridge --------------------
    port def OrderEvents {
        out item placed : OrderPlaced;
    }

    port def ShipmentEvents {
        out item shipped : OrderShipped;
    }
}

package Applications {
    doc /* The shop's own code, in four parts, one for each stage an order
         * meets. Each module is built as one of the platform's services, or
         * the infrastructure's, and says which with `:>`. */

    package Storefront {
        doc /* What the customer's browser runs. */
        private import Functions::*;
        private import SystemRequirements::*;
        private import Platform::*;
        private import Infrastructure::*;

        part def StorefrontApp :> S3 {
            doc /* Keeps the cart in the browser until the customer orders. Its
                 * files are served through CloudFront, and it calls the back
                 * end through API Gateway. */
            ref part cdn : CloudFront;
            ref part api : ApiGateway;
            perform sale.takeOrders.keepCart;
            perform sale.informCustomers.showOrderStatus;
            satisfy 'Guest cart';
            satisfy 'Order status';

            port catalogue : ~Apis::CatalogueApi;
            port orders : ~Apis::OrderApi;
        }
    }

    package Catalogue {
        doc /* The products, and finding them. */
        private import Functions::*;
        private import SystemRequirements::*;
        private import Platform::*;

        part def CatalogueFunction :> Lambda {
            perform sale.presentCatalogue;
            satisfy 'Product search';

            port catalogue : Apis::CatalogueApi;
        }

        part def ProductTable :> DynamoDB {
            satisfy 'Catalogue size';
        }
    }

    package Ordering {
        doc /* Taking an order and its payment. Says what happened, and leaves
             * the rest to whoever subscribes. */
        private import Functions::*;
        private import SystemRequirements::*;
        private import Platform::*;

        part def OrderFunction :> Lambda {
            doc /* Publishes each order placed on EventBridge. */
            ref part bus : EventBridge;
            perform sale.takeOrders.recordOrder;
            satisfy 'Paid orders';
            satisfy 'Paid orders'.'Confirmation time';

            port orders : Apis::OrderApi;
            port payment : ~Apis::PaymentApi;
            port events : Apis::OrderEvents;
        }

        part def PaymentFunction :> Lambda {
            doc /* Hands the card to the payment provider; card numbers never
                 * reach the shop's own tables. */
            perform sale.takeOrders.takePayment;
            satisfy 'Paid orders'.'Card details';

            port payment : Apis::PaymentApi;
            port provider : ~Apis::ProviderApi;
        }

        part def OrderTable :> DynamoDB;
    }

    package Fulfilment {
        doc /* Getting the goods to the customer, and saying so. */
        private import Functions::*;
        private import SystemRequirements::*;
        private import Platform::*;

        part def FulfilmentFunction :> Lambda {
            doc /* Publishes each shipment on EventBridge. */
            ref part bus : EventBridge;
            perform sale.fulfilOrders;
            satisfy 'Order fulfilment';

            port orders : ~Apis::OrderEvents;
            port shipments : Apis::ShipmentEvents;
        }

        part def NotifyFunction :> Lambda {
            doc /* Mails the customer through SES. */
            ref part mail : SES;
            perform sale.informCustomers.notifyCustomer;
            satisfy 'Order emails';

            port orders : ~Apis::OrderEvents;
            port shipments : ~Apis::ShipmentEvents;
        }
    }
}

package Platform {
    doc /* The services the applications run on and call. AWS runs them, and
         * runs as many of each at once as there are calls, so none is a server
         * the shop looks after. ortho knows the names in OMG's library, but no
         * vendor's, so they are declared here. */
    private import SystemRequirements::*;
    private import Infrastructure::*;

    // In the order a call meets them. What the shop stands on meets what no
    // module of it can: staying open, and growing with a peak.
    part def ApiGateway {
        doc /* Takes the storefront's calls at CloudFront's edge, near the
             * customer, and hands each to its function. */
        ref part edge : CloudFront;
        satisfy 'Availability';
        satisfy 'Peak load';
    }
    part def Lambda {
        doc /* Runs a function when it is called, from code kept in S3. */
        ref part code : S3;
        satisfy 'Availability';
        satisfy 'Peak load';
    }
    part def DynamoDB {
        satisfy 'Availability';
        satisfy 'Peak load';
    }
    part def EventBridge {
        doc /* Passes each event on to the functions that subscribe to it, and
             * tries again while one cannot take it. */
        satisfy 'Availability';
    }
    part def SES {
        doc /* Sends mail. */
    }
}

package Infrastructure {
    doc /* Where files are kept, and the network that brings them to the
         * customer, both AWS's in data centres of its own. */
    private import SystemRequirements::*;

    part def CloudFront {
        doc /* Serves from caches near each customer, so a peak hardly reaches
             * the shop. */
        satisfy 'Availability';
        satisfy 'Peak load';
    }
    part def S3 {
        doc /* Keeps files: the storefront's, and the functions' code. */
        satisfy 'Availability';
    }
}

// The stack, the top level. The applications are detailed one level down in a
// view of their own, and each of their parts one level further. The platform
// and the infrastructure are drawn in full already, their services by name, so
// they have no view below.
view 'Implementation view — Web Shop' : StandardViewDefinitions::GeneralView {
    expose Applications;
    expose Platform;
    expose Infrastructure;
}
view 'Implementation view — Applications' : StandardViewDefinitions::GeneralView {
    expose Applications;
}
view 'Implementation view — Storefront' : StandardViewDefinitions::GeneralView {
    expose Applications::Storefront;
}
view 'Implementation view — Catalogue' : StandardViewDefinitions::GeneralView {
    expose Applications::Catalogue;
}
view 'Implementation view — Ordering' : StandardViewDefinitions::GeneralView {
    expose Applications::Ordering;
}
view 'Implementation view — Fulfilment' : StandardViewDefinitions::GeneralView {
    expose Applications::Fulfilment;
}
