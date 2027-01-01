---
title: Billing
description: Manage billing for your Zed subscription, including payment methods, invoices, and sales tax information for individual and organization accounts.
---

# Billing

Zed uses Stripe for payment processing. Plans that require payment do so via credit card or other supported payment methods. Individual Pro subscriptions also use Orb for invoicing.

For details on what's included in each plan, see [Plans & Pricing](./plans-and-pricing.md).

## Individual billing {#individual}

### Billing information {#settings}

Access billing information and settings from your [Zed dashboard](https://dashboard.zed.dev).
This page embeds data from Orb, our invoicing partner.

### Billing cycles {#billing-cycles}

Zed is billed on a monthly basis based on the date you initially subscribe.

### Payment failures {#payment-failures}

If payment of an invoice fails, email [billing-support@zed.dev](mailto:billing-support@zed.dev) for assistance.

### Invoice history {#invoice-history}

You can access your invoice history from the Billing page at [dashboard.zed.dev](https://dashboard.zed.dev) by clicking `Invoice history` within the embedded Orb portal.

If you require historical Stripe invoices, email [billing-support@zed.dev](mailto:billing-support@zed.dev).

## Organization billing {#organization}

Zed Business consolidates your team's costs. Paid Business seats appear on one bill, with no separate invoices per member. For a full feature overview, see [Zed Business](../business/overview.md).

### Billing dashboard {#dashboard}

Owners, admins, and Billing Managers can access billing information at [dashboard.zed.dev](https://dashboard.zed.dev). The dashboard shows the current plan and links to update billing details, tax ID information, and payment information. You can also access invoice history through the Orb billing portal.

Use the Billing Manager role for someone who needs billing access but does not need a paid Business seat. Billing Managers can view subscription usage, update billing details and payment methods, and access invoice history. They cannot manage members, change organization settings, or cancel the subscription. For the full permissions list, see [Roles](../roles.md#role-billing-manager).

### Invoice history {#org-invoice-history}

Owners, admins, and Billing Managers can access an organization's invoice history from the Billing page at [dashboard.zed.dev](https://dashboard.zed.dev) by clicking `Invoice history` within the embedded Orb portal.

If you require historical Stripe invoices, email [billing-support@zed.dev](mailto:billing-support@zed.dev).

## Updating billing information {#updating-billing-info}

From the **Billing** page in the [Zed dashboard](https://dashboard.zed.dev), you can update your billing email, name, address, tax ID information, and payment method. For organization plans, owners, admins, and Billing Managers can make these updates.

To send invoices and receipts to a different address than your Zed account email, enter a **Billing Email** during checkout or open **Billing > Billing Details > Edit** in the dashboard. Leave the **Billing Email** field blank when updating other details to keep your current billing email. Changing your billing email does not change your Zed account sign-in email.

Changes to billing information will **only** affect future invoices. We cannot modify historical invoices. Email [billing-support@zed.dev](mailto:billing-support@zed.dev) with any questions.

## Sales tax {#sales-tax}

Zed partners with [Sphere](https://www.getsphere.com/) to calculate indirect tax rates for invoices, based on customer location and the product being sold. Tax is listed as a separate line item on invoices, based preferentially on your billing address, followed by the card issue country known to Stripe.

If you have a tax ID, such as a VAT or GST ID, you can add it during checkout or update it later from the Billing page. Check the box that denotes you as a business.

Changes to tax IDs and addresses will **only** affect future invoices. We cannot modify historical invoices.

Email [billing-support@zed.dev](mailto:billing-support@zed.dev) with any tax questions.
