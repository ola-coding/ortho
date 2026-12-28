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
// decides which computer runs what. The shop as a whole is at the end, with the
// requirements it meets.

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
    item def CardDetails;
    // What the payment provider gives for card details, to charge the card by.
    item def CardToken;
    item def PaymentRequest {
        item card : CardToken;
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
        in item card : CardToken;
        out item order : Order;
    }

    port def PaymentApi {
        in item request : PaymentRequest;
        out item result : PaymentResult;
    }

    // --- the payment provider's own APIs, called over the internet -
    // The customer's browser calls this one, past the shop.
    port def CardApi {
        in item card : CardDetails;
        out item token : CardToken;
    }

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
        private import Platform::*;
        private import Infrastructure::*;

        part def StorefrontApp :> S3 {
            doc /* Keeps the cart in the browser until the customer orders, and
                 * hands the card details from there straight to the payment
                 * provider, for a token. Its files are served through
                 * CloudFront, and it calls the back end through API Gateway. */
            ref part cdn : CloudFront;
            ref part api : ApiGateway;
            perform sale.takeOrders.keepCart;
            perform sale.informCustomers.showOrderStatus;

            port catalogue : ~Apis::CatalogueApi;
            port orders : ~Apis::OrderApi;
            port card : ~Apis::CardApi;
        }
    }

    package Catalogue {
        doc /* The products, and finding them. */
        private import Functions::*;
        private import Platform::*;

        part def CatalogueFunction :> Lambda {
            perform sale.presentCatalogue;

            port catalogue : Apis::CatalogueApi;
        }

        part def ProductTable :> DynamoDB {
        }
    }

    package Ordering {
        doc /* Taking an order and its payment. Says what happened, and leaves
             * the rest to whoever subscribes. */
        private import Functions::*;
        private import Platform::*;

        part def OrderFunction :> Lambda {
            doc /* Publishes each order placed on EventBridge. */
            ref part bus : EventBridge;
            perform sale.takeOrders.recordOrder;

            port orders : Apis::OrderApi;
            port payment : ~Apis::PaymentApi;
            port events : Apis::OrderEvents;
        }

        part def PaymentFunction :> Lambda {
            doc /* Has the payment provider charge the card, by its token: the
                 * card details never reach the shop's functions or tables. */
            perform sale.takeOrders.takePayment;

            port payment : Apis::PaymentApi;
            port provider : ~Apis::ProviderApi;
        }

        part def OrderTable :> DynamoDB;
    }

    package Fulfilment {
        doc /* Getting the goods to the customer, and saying so. */
        private import Functions::*;
        private import Platform::*;

        part def FulfilmentFunction :> Lambda {
            doc /* Publishes each shipment on EventBridge. */
            ref part bus : EventBridge;
            perform sale.fulfilOrders;

            port orders : ~Apis::OrderEvents;
            port shipments : Apis::ShipmentEvents;
        }

        part def NotifyFunction :> Lambda {
            doc /* Mails the customer through SES. */
            ref part mail : SES;
            perform sale.informCustomers.notifyCustomer;

            port orders : ~Apis::OrderEvents;
            port shipments : ~Apis::ShipmentEvents;
        }

        part def StockTable :> DynamoDB;
    }
}

package Platform {
    doc /* The services the applications run on and call. AWS runs them, and
         * runs as many of each at once as there are calls, so none is a server
         * the shop looks after. ortho knows the names in OMG's library, but no
         * vendor's, so they are declared here. */
    private import Infrastructure::*;

    private import ScalarValues::*;

    // In the order a call meets them. Each one's availability is what AWS's
    // service level agreement for it commits to, of every month.
    part def ApiGateway {
        doc /* Takes the storefront's calls at CloudFront's edge, near the
             * customer, and hands each to its function. */
        ref part edge : CloudFront;
        attribute availability : Real = 0.9995;
    }
    part def Lambda {
        doc /* Runs a function when it is called, from code kept in S3. */
        ref part code : S3;
        attribute availability : Real = 0.9995;
    }
    part def DynamoDB {
        attribute availability : Real = 0.9999;
    }
    part def EventBridge {
        doc /* Passes each event on to the functions that subscribe to it, and
             * tries again while one cannot take it. */
        attribute availability : Real = 0.9999;
    }
    part def SES {
        doc /* Sends mail. */
    }
}

package Infrastructure {
    doc /* Where files are kept, and the network that brings them to the
         * customer, both AWS's in data centres of its own. */
    private import ScalarValues::*;

    part def CloudFront {
        doc /* Serves from caches near each customer, so a peak hardly reaches
             * the shop. */
        attribute availability : Real = 0.999;
    }
    part def S3 {
        doc /* Keeps files: the storefront's, and the functions' code. */
        attribute availability : Real = 0.999;
    }
}

package Shop {
    doc /* The shop as built, from the modules and services above. No view draws it:
         * it holds what is true of the shop as a whole, the requirements it
         * satisfies and what is responsible for each. */
    private import SystemRequirements::*;
    private import ScalarValues::*;

    // The subject of every use case, opened up.
    part def WebShop :> SystemUseCases::WebShop {
        part cdn : Infrastructure::CloudFront;
        part api : Platform::ApiGateway;
        part bus : Platform::EventBridge;
        part mail : Platform::SES;

        part storefront : Applications::Storefront::StorefrontApp;
        part catalogue : Applications::Catalogue::CatalogueFunction;
        part productTable : Applications::Catalogue::ProductTable;
        part orders : Applications::Ordering::OrderFunction;
        part payments : Applications::Ordering::PaymentFunction;
        part orderTable : Applications::Ordering::OrderTable;
        part fulfilment : Applications::Fulfilment::FulfilmentFunction;
        part stockTable : Applications::Fulfilment::StockTable;
        part notifier : Applications::Fulfilment::NotifyFunction;

        // An order needs all of these at once, so the shop is open only while
        // every one of them is.
        attribute openForOrders : Real = cdn.availability * storefront.availability * api.availability
            * orders.availability * payments.availability * orderTable.availability;

        satisfy 'Product search';
        satisfy 'Catalogue size';
        satisfy 'Guest cart';
        satisfy 'Paid orders';
        satisfy 'Order fulfilment';
        satisfy 'Order status';
        satisfy 'Order emails';
        satisfy 'Availability' { attribute :>> availability = openForOrders; }
        satisfy 'Peak load';

        allocate 'Product search' to catalogue;
        allocate 'Catalogue size' to productTable;
        allocate 'Guest cart' to storefront;
        allocate 'Paid orders' to orders;
        allocate 'Paid orders'.'Card details' to storefront;
        allocate 'Paid orders'.'Confirmation time' to orders;
        allocate 'Order fulfilment'.'Stock reservation' to fulfilment;
        allocate 'Order fulfilment'.'Stock reservation' to stockTable;
        allocate 'Order fulfilment'.'Pick list' to fulfilment;
        allocate 'Order fulfilment'.'Shipment booking' to fulfilment;
        allocate 'Order status' to storefront;
        allocate 'Order emails' to notifier;
        allocate 'Availability' to cdn;
        allocate 'Availability' to storefront;
        allocate 'Availability' to api;
        allocate 'Availability' to orders;
        allocate 'Availability' to payments;
        allocate 'Availability' to orderTable;
        allocate 'Peak load' to cdn;
        allocate 'Peak load' to api;
        allocate 'Peak load' to orders;
        allocate 'Peak load' to orderTable;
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
