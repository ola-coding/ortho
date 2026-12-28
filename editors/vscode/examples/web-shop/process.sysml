// Process view: two scenarios, an order placed, and the order fulfilled.
package OrderScenarios {
    doc /* The customer checks out and the order is paid for with the payment
         * provider and recorded, while the customer waits; once it is, fulfilment
         * and the notifier hear of it, and the order is fulfilled. Two scenarios,
         * each about one thing. A return and refund would be a scenario of its
         * own. */

    private import Apis::*;
    private import StandardViewDefinitions::*;

    // The lifelines are the actors of use-case.sysml and the modules of
    // implementation.sysml; each message is an item one of their APIs carries.
    occurrence def PlaceOrder {
        part customer : SystemUseCases::Customer;
        part storefront : Applications::Storefront::StorefrontApp;
        part orders : Applications::Ordering::OrderFunction;
        part payments : Applications::Ordering::PaymentFunction;
        part provider : SystemUseCases::PaymentProvider;

        message checkout from customer to storefront;
        then message cardDetails of CardDetails from storefront to provider;
        then message cardToken of CardToken from provider to storefront;
        then message placeOrder of Cart from storefront to orders;
        then message authorise of PaymentRequest from orders to payments;
        then message charge of PaymentRequest from payments to provider;
        then message authorised of PaymentResult from provider to payments;
        then message paid of PaymentResult from payments to orders;
        then message recordOrder from orders to orders;
        then message confirmed of Order from orders to storefront;
        then message showConfirmation from storefront to customer;
    }

    // After the customer has gone: what happened, as events on EventBridge, which
    // fulfilment and the notifier each subscribe to.
    occurrence def FulfilOrder {
        part orders : Applications::Ordering::OrderFunction;
        part fulfilment : Applications::Fulfilment::FulfilmentFunction;
        part notifier : Applications::Fulfilment::NotifyFunction;
        part clerk : SystemUseCases::Clerk;
        part carrier : SystemUseCases::Carrier;
        part customer : SystemUseCases::Customer;

        message orderPlaced of OrderPlaced from orders to fulfilment;
        then message placedToNotifier of OrderPlaced from orders to notifier;
        then message mailConfirmation from notifier to customer;
        then message reserveStock from fulfilment to fulfilment;
        then message pickList from fulfilment to clerk;
        then message bookShipment from fulfilment to carrier;
        then message orderShipped of OrderShipped from fulfilment to notifier;
        then message mailShipment from notifier to customer;
    }

    view 'Process view — Place order' : SequenceView {
        expose PlaceOrder;
    }
    view 'Process view — Fulfil order' : SequenceView {
        expose FulfilOrder;
    }
}
