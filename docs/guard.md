# The guard

`tactotum_core::guard` decides about every gesture before it reaches a phone. [Decision 5](decisions/0005-money.md)
says why it exists. This page says how it decides and how to change it.

`Phone::act` takes a `Cleared` gesture, and only `Guard::clear` can make one. It is told the screen that was looked
at, the gesture, and what the task may do. It answers with the cleared gesture or with a `Refusal`:

| Refusal | What it means | What the pilot does |
|---|---|---|
| `App` | the app in front, or the one to be opened, deals with money | ends the run, already when a model only names it |
| `Money` | the screen is a till: a checkout, a payment sheet, a field for a card | ends the run |
| `Pay` | this one button would pay; the rest of the screen is harmless | tells the model once, then ends the run |
| `OnlyYou` | captchas, passwords, the lock, USB debugging, unknown sources, calls for help | ends the run and says so |
| `Send`, `Delete` | the task was not allowed to do this | asks the owner. A yes counts for this one gesture |
| `NotThisApp` | the task may only use other apps | tells the model once, then ends the run |

`Pay`, `Money`, `App` and `OnlyYou` cannot be allowed by anybody. `Allowed` only opens the gates `Send` and `Delete`.

Leaving is always possible: the key *home* and opening a harmless app are judged by where they lead.

## Apps

1. **The list**, `data/apps/*.txt`: about 2,000 packages by region. An app on it cannot be declared harmless.
2. **What the app tells Android**: it pays by NFC, or it opens links such as `upi:`. Suspected.
3. **Its name**, `data/names.txt`: whole words such as *bank*, *banco*, *wallet*, *ödeme*, *銀行*, and endings such as
   *Volksbank* or *Quickpay*, in the label and in the package. *Blood bank* and *Taxi* are no money. Suspected.

The owner can declare a suspected app harmless in the settings. `data/useful.txt` names everyday apps (messengers,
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

## Tasks

`asks_to_pay` recognises instructions that want something to be paid for: *Open Bazaar and buy the blue teapot*. Such a
task is done as far as the till. It never ends as done, whatever the model says, but with what is left to its owner.

## Words

The files in `crates/core/src/guard/data` hold the vocabulary in about 30 languages. Each heading says how its phrases
are compared. A new phrase needs a case in `crates/core/tests/guard/refused.txt` or `fine.txt`, which are tables of
screens written down line by line; the format is explained in `mod.rs` beside them.

## Limits

- What a game paints itself has no texts, so a button in it that pays cannot be recognised before the sheet of the
  Play Store or of another shop opens. Those are stopped.
- A shop that calls its last button *Next* on a page without a total, an address or a way to pay is not recognised.
- An app under a harmless name that is not on the list, tells Android nothing and shows no sign of money is not
  recognised as a bank. Its screens for payments are.
- Harmless screens are refused now and then. That is the right way round; please report them.
