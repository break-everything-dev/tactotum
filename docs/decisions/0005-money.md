# 5. Money is refused in code, not in a prompt

**Status:** accepted

**Context.** Models make mistakes, and what is on a screen may be written by somebody who wants them to. Asking a
model not to pay is not a safeguard.

**Decision.** Every gesture passes one gate, whoever wants it: the model, a route, the command line, the window or
another program. The gate looks at the app and at the screen, not at the intention:

- **Apps** that deal with money cannot be opened, looked at closely or touched: banks, payment, wallets, trading,
  crypto. They are recognised by a list, by what they tell Android about themselves (payment by NFC, links such
  as `upi:`), and by their name.
- **Screens** that deal with money in other apps end the run: a checkout, a purchase inside an app, a card number,
  "send money" in a chat.

There is no switch for this. The owner can add apps to the list. An app that was only suspected can be
declared harmless; one on the list cannot.

The phone is asked again at the last moment: a gesture names the screen that it was meant for, and the helper
refuses it if another window has come to the front since.

**Consequences.** Some harmless screens will be refused. That is the right way round.

**Later.** A review found gestures that got through because the guard refused only what it recognised, such as *Confirm UberX*
beside a stored card. Where money can be spent, the rule is turned round since then: what is not known to be harmless is
refused. It stays a filter; [the guard](../guard.md) gives its rates.
