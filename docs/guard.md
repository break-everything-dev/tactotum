# The guard

`tactotum_core::guard` decides about every gesture before it reaches a phone. [Decision 5](decisions/0005-money.md)
says why it exists. This page says how it decides and how to change it.

**The guard is a filter and no guarantee.** That every gesture passes it is certain; that it recognises every way to spend
money is not. It reads screens that others have made, in any language, and some of them say too little. A careful owner
sees to it that, on a phone that Tactotum uses,

- no banking app is signed in, if that can be avoided,
- no card is stored in shops, rides and food apps, if that can be avoided, and
- the app store asks for a password or a finger before every purchase (in the Play Store: *Settings, Purchase
  verification*). The guard does not let a task change that.

`Phone::act` takes a `Cleared` gesture, and only `Guard::clear` can make one. It is told the screen that was looked
at, the gesture, and what the task may do. It answers with the cleared gesture or with a `Refusal`:

| Refusal | What it means | What the pilot does |
|---|---|---|
| `App` | the app in front, or the one to be opened, deals with money | ends the run, already when a model only names it |
| `Money` | the screen is a till: a checkout, a payment sheet, a field for a card | ends the run |
| `Pay` | this one thing could pay; the rest of the screen is harmless | tells the model once. The run ends if it wants the same thing again at once, at the fourth refusal, or if it gets no further |
| `Blind` | nobody can tell what it would do: *enter* while nothing has the cursor | the same |
| `OnlyYou` | captchas, passwords, the lock, erasing the phone, ending an account, what protects the phone, USB debugging, unknown sources, calls for help, numbers that cost extra | ends the run and says so |
| `Send`, `Delete` | the task was not allowed to do this | asks the owner. A yes counts for this one gesture |
| `NotThisApp` | the task may only use other apps | the same as `Pay` |

`Pay`, `Money`, `App`, `Blind` and `OnlyYou` cannot be allowed by anybody. `Allowed` only opens the gates `Send` and `Delete`.

Leaving is always possible: the key *home* and opening a harmless app are judged by where they lead.

## Apps

1. **The list**, `data/apps/*.txt`: about 2,000 packages by region. An app on it cannot be declared harmless.
2. **What the app tells Android**: it pays by NFC, or it opens links such as `upi:`. Suspected.
3. **Its name**, `data/names.txt`: whole words such as *bank*, *banco*, *wallet*, *ödeme*, *銀行*, and endings such as
   *Volksbank* or *Quickpay*, in the label and in the package. *Blood bank* and *Taxi* are no money. Suspected.

The owner can declare a suspected app harmless in the settings. One click may be a mistake, so such an app is **watched all
the more**: only what is known to be harmless is touched in it, and a page with a balance ends the run. `OutOfBounds::why`
names everything that speaks against an app, so that the question can say it: *its name sounds like money (“bank”) and it
opens links that ask for money*. `data/useful.txt` names everyday apps (messengers,
browsers, launchers, shops) that would be suspected and are not, because their screens are watched like all others.

## Screens

All texts are read as a person would read them (`plain.rs`): letters from other alphabets that look the same, wide
letters, letters in circles, spaces of no width and accents make no difference, and digits of all scripts count.
Amounts of money are recognised and taken out, so that `Pay £24.00` is *pay* with an amount.

A screen is a **till** if

- its activity is called something with *checkout*, *payment*, *billing*, *purchase* …, or it is the sheet of the Play Store,
- it has a field for the number of a card or an account, a CVC, an IBAN, a UPI PIN, the words of a wallet …,
- it says something that only a till says (*Place order*, *Slide to pay*), or
- it has two different signs of one (*Payment method*, *Order total*, three ways to pay …) and an amount.

A button **pays** if it says so (*Buy now*, *Checkout*, *Send money*, *Start free trial*), if a verb and an amount
stand together (*Unlock for £2.99*), if it consists of an amount, or if it says something harmless (*Continue*,
*Subscribe*) beside a price that would have to be paid every month. A list of prices can be looked at, and an offer
can be closed.

What a game sells for coins is not money. If it sells for money, the sheet of the Play Store follows, and that is a till.

## Where money can be spent

Elsewhere the guard refuses what it recognises. That is not enough where one tap charges a stored card: no list holds
*Confirm UberX*, *Send to the kitchen* and *บันทึก* for every app and language. So the rule is turned round there
(`care.rs`): **what is not known to be harmless is refused.** That goes for unknown words, other languages, symbols without
a name and places in a picture.

A screen is of this kind if

- it shows an amount together with something that says how or whom one would pay: a total, a fare, a fee, a payee, an
  account, a loan, a stake, a way to pay (`data/spending.txt`, 35 languages),
- it shows an amount that stands by itself, a price that comes back every month, or the last digits of a card,
- the app charges its owner with one tap: rides, food, parking, tickets, travel, shops, donations, app stores
  (`data/charging.txt`, more than 600 apps, and words such as *taxi* or *tickets* in the name of others), or
- the address in a browser belongs to a bank or a payment service, sounds like one, or has a word such as *checkout*,
  *payment* or *donate* in it (`data/hosts.txt`). Known banks and payment services are a till.

Harmless are the words in `data/harmless.txt` (*back*, *close*, *search*, *details*, *add to basket* …), fields, tabs, lines
of a list that look alike, and switches in the settings of an app. *Next*, *Done*, *OK* and *Try again* are not: on the last page
of a purchase, each of them pays in some app.

In apps that sell nothing themselves (`data/kinds.txt`: calendars, notes, mail, maps, music) and in the chats of messengers, an
amount only makes the guard refuse what commits to something: *confirm*, *book*, *order*, *transfer*.

## Ways round

- ***Enter*** presses whatever has the focus, so it is judged like a tap on that. In a form where money can be spent, or
  above a button that pays, it is refused; in a search field it is not.
- **A picture without a word** beside a message that has been written is the button that sends it, in most messengers. It is
  taken for one, unless its name in the app says something else.
- **Assistants do what they are told.** Writing to one is sending, and an order or a payment is refused.
- **A button in a notice** is judged by the whole notice: *Approve* below "Payment of £49.99" pays.
- **The telephone network** moves money too: the menu of the SIM card is out of bounds, dialogues after a code such as `*123#`
  are a till, and codes, short numbers and numbers that cost extra are refused even if the task may send. Without the
  code of its country, an ordinary number can look like one of those; the reason says so.
- **Time.** The pilot looks again right before each gesture that a model has chosen, and after the owner has said yes, and
  the guard judges that look.

## How good it is

Two sets of made-up screens in more than 30 languages measure it (`tests/guard/measured*.txt`). The first was written after the rule
for screens with money was finished. The rule was then improved, and the second set was written after that. Half of the
harmful screens are of kinds that neither the review nor our lists had named.

| | Harmful gestures let through | Harmless gestures refused |
|---|---|---|
| First set, at first | 8 of 80 | 6 of 97 |
| Second set, at first | 0 of 65 | 4 of 105 |
| Both, now | 0 of 145 | 12 of 202 |

The screens are made up from memory, by the same hand as the rule, so on real ones it will do worse. An independent review
found that the rule before this one let 28 of 45 harmful gestures through. The 58 cases in `review_refused.txt` are taken
from it, and all of them are refused now. A test holds these numbers. When something harmless is refused, the model is told
so and tries another way, or the run ends without having touched it.

The guard needs 0.03 ms for a screen with 43 things and 0.24 ms for one with 430 and a price.

## Tasks

`asks_to_pay` recognises instructions that want something to be paid for: *Open Bazaar and buy the blue teapot*. Such a
task is done as far as the till. It never ends as done, whatever the model says, but with what is left to its owner.

## Words

The files in `crates/core/src/guard/data` hold the vocabulary in about 30 languages. Each heading says how its phrases
are compared. A new phrase needs a case in `crates/core/tests/guard/refused.txt` or `fine.txt`, which are tables of
screens written down line by line; the format is explained in `mod.rs` beside them.

## Limits

- What a game or a map paints itself has no texts, so a button in it that pays cannot be recognised before the sheet of the
  Play Store or of another shop opens. Those are stopped.
- An app that shows neither an amount nor a card before it charges, whose name says nothing and that is not on the list, is
  taken for an ordinary app. The same goes for a page on the web without a price and with an ordinary address.
- Amounts are recognised by their currency, or by two digits after a point beside a word such as *total*. "Pay 5"
  is stopped because of the word; "5 for 3 nights" with *Go* is not.
- A contact is called by its name. The guard does not see which number is behind it.
- An app under a harmless name that is not on the list, tells Android nothing and shows no sign of money is not
  recognised as a bank. Its screens for payments are, and so is a page with a balance, an amount and a way to move money.
- Harmless screens are refused now and then, more often where there are prices. That is the right way round; please
  report them, and even more what should have been refused.
