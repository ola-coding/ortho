# Requirements — Web Shop

<sub>Rendered by ortho from [requirements.sysml](../requirements.sysml). Edit the model, not this file.</sub>

What the web shop shall do for its customers and its staff.

14 requirements, all satisfied, all verified. To be resolved: [REQ-2](#catalogue-size), [REQ-4.2](#confirmation-time).

## Product search

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-1 | When a customer searches for a word, the shop shall show the products with that word in their name or description, the first within 1 s. | Shoppers who wait for results leave for another shop. | — |

| Defined by | Subject | Attributes | Require constraints |
|:---|:---|:---|:---|
| [TimeLimit](../requirements.sysml#L20) | `shop : WebShop` | `actual : DurationValue`<br>`limit : DurationValue = 1 [s]` | `actual <= limit` |

## Catalogue size

| ID | Statement | Status |
|:---|:---|:---|
| REQ-2 | The shop shall hold at least 10 000 products, each with a name, a description, a price and a picture. | TBR |

| Subject | Attributes | Require constraints |
|:---|:---|:---|
| `shop : WebShop` | `products : Integer` | `products >= 10000` |

## Guest cart

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-3 | The shop shall keep a customer's cart until the customer orders, signed in or not. | Asked to register before they buy, many shoppers do not. | — |

| Subject |
|:---|
| `shop : WebShop` |

## Paid orders

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-4 | When a customer checks out, the shop shall record the order once its payment is authorised. | No stock is then reserved, and nothing shipped, for an order no one paid for. | — |

| Subject |
|:---|
| `shop : WebShop` |

### Card details

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-4.1 | When a customer pays, the shop shall pass the card details straight to the payment provider. | A shop that never touches card data falls under far fewer PCI DSS requirements. | — |

### Confirmation time

| ID | Statement | Status |
|:---|:---|:---|
| REQ-4.2 | When a customer checks out, the shop shall confirm the paid order within 5 s. | TBR |

| Defined by | Subject | Attributes | Require constraints |
|:---|:---|:---|:---|
| [TimeLimit](../requirements.sysml#L20) | `shop : WebShop` | `actual : DurationValue`<br>`limit : DurationValue = 5 [s]` | `actual <= limit` |

## Order fulfilment

| ID | Statement | Status |
|:---|:---|:---|
| REQ-5 | The shop shall see every paid order through from its stock to the carrier. | — |

| Subject |
|:---|
| `shop : WebShop` |

### Stock reservation

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-5.1 | When an order is placed, the shop shall reserve its stock. | The last item of a product is then never sold twice. | — |

### Pick list

| ID | Statement | Status |
|:---|:---|:---|
| REQ-5.2 | The shop shall list the orders for the clerk to pick and pack, oldest first. | — |

### Shipment booking

| ID | Statement | Status |
|:---|:---|:---|
| REQ-5.3 | When an order is packed, the shop shall book its collection with the carrier. | — |

## Order status

| ID | Statement | Status |
|:---|:---|:---|
| REQ-6 | The shop shall show customers the status of each of their orders. | — |

| Subject |
|:---|
| `shop : WebShop` |

## Order emails

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-7 | When an order is placed or ships, the shop shall email the customer. | Customers who know where their order is do not write to ask. | — |

| Subject |
|:---|
| `shop : WebShop` |

## Availability

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-8 | While its payment provider is open, the shop shall be open for orders 99.5 % of every month. | Every hour the shop is down loses that hour's orders. More than this no one can promise, as the services it is built from promise 99.9 to 99.99 % each, and an order needs them all. | — |

| Subject | Attributes | Require constraints |
|:---|:---|:---|
| `shop : WebShop` | `availability : Real` | `availability >= 0.995` |

## Peak load

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-9 | While orders arrive at up to ten times their usual rate, the shop shall take them all, as it is set up. | A sale, or a mention in the press, brings peaks no one schedules. | — |

| Subject |
|:---|
| `shop : WebShop` |

## Traceability

| ID | Requirement | Allocated to | Satisfied by | Verified by |
|:---|:---|:---|:---|:---|
| [REQ-1](#product-search) | Product search | [CatalogueFunction](../implementation.sysml#L117) | [WebShop](../implementation.sysml#L241): no value for actual | [Search test](../verification.sysml#L11) (Test) |
| [REQ-2](#catalogue-size) | Catalogue size | [ProductTable](../implementation.sysml#L123) | [WebShop](../implementation.sysml#L241): no value for products | [Search test](../verification.sysml#L11) (Test) |
| [REQ-3](#guest-cart) | Guest cart | [StorefrontApp](../implementation.sysml#L96) | [WebShop](../implementation.sysml#L241) | [Checkout test](../verification.sysml#L22) (Test) |
| [REQ-4](#paid-orders) | Paid orders | [OrderFunction](../implementation.sysml#L133) | [WebShop](../implementation.sysml#L241) | [Checkout test](../verification.sysml#L22) (Test) |
| [REQ-4.1](#card-details) | &emsp;Card details | [StorefrontApp](../implementation.sysml#L96) | through [REQ-4](#paid-orders) | [Card data inspection](../verification.sysml#L34) (Inspection) |
| [REQ-4.2](#confirmation-time) | &emsp;Confirmation time | [OrderFunction](../implementation.sysml#L133) | through [REQ-4](#paid-orders): no value for actual | [Checkout test](../verification.sysml#L22) (Test) |
| [REQ-5](#order-fulfilment) | Order fulfilment | — | [WebShop](../implementation.sysml#L241) | [Fulfilment demonstration](../verification.sysml#L44) (Demonstration) |
| [REQ-5.1](#stock-reservation) | &emsp;Stock reservation | [FulfilmentFunction](../implementation.sysml#L160), [StockTable](../implementation.sysml#L178) | through [REQ-5](#order-fulfilment) | [Fulfilment demonstration](../verification.sysml#L44) (Demonstration) |
| [REQ-5.2](#pick-list) | &emsp;Pick list | [FulfilmentFunction](../implementation.sysml#L160) | through [REQ-5](#order-fulfilment) | [Fulfilment demonstration](../verification.sysml#L44) (Demonstration) |
| [REQ-5.3](#shipment-booking) | &emsp;Shipment booking | [FulfilmentFunction](../implementation.sysml#L160) | through [REQ-5](#order-fulfilment) | [Fulfilment demonstration](../verification.sysml#L44) (Demonstration) |
| [REQ-6](#order-status) | Order status | [StorefrontApp](../implementation.sysml#L96) | [WebShop](../implementation.sysml#L241) | [Fulfilment demonstration](../verification.sysml#L44) (Demonstration) |
| [REQ-7](#order-emails) | Order emails | [NotifyFunction](../implementation.sysml#L169) | [WebShop](../implementation.sysml#L241) | [Fulfilment demonstration](../verification.sysml#L44) (Demonstration) |
| [REQ-8](#availability) | Availability | [CloudFront](../implementation.sysml#L222), [StorefrontApp](../implementation.sysml#L96), [ApiGateway](../implementation.sysml#L193), [OrderFunction](../implementation.sysml#L133), [PaymentFunction](../implementation.sysml#L143), [OrderTable](../implementation.sysml#L152) | [WebShop](../implementation.sysml#L241): met, 0.996405 ≥ 0.995 | [Availability analysis](../verification.sysml#L59) (Analysis) |
| [REQ-9](#peak-load) | Peak load | [CloudFront](../implementation.sysml#L222), [ApiGateway](../implementation.sysml#L193), [OrderFunction](../implementation.sysml#L133), [OrderTable](../implementation.sysml#L152) | [WebShop](../implementation.sysml#L241) | [Peak load test](../verification.sysml#L69) (Test) |
