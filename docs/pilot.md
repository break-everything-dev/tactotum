# The pilot

`tactotum-pilot` gets a task done on a phone: it looks, decides, acts and looks again. `run` is all that the service
needs. It is given a `Job` (what to do, what is allowed, how it was done before, what is remembered), a `Phone`, up to
three `Models`, the [guard](guard.md) and a `Company` that is told what goes on and can be asked. It returns a `Report`.

The aim is to take no longer than a person would. A model needs seconds for an answer and everything else milliseconds,
so nearly every idea on this page is a way of asking less often, or of asking a shorter question.

## Working it out

The first time, a model decides about each step:

1. **Look.** The pilot waits until the screen has followed the last gesture and stands still. What moves by itself, such
   as a clock or a film, does not hold it up. A window that holds nothing yet gets up to 30 seconds.
2. **Check.** It ends here if the screen is about money, or if only a person can go on: the lock, a captcha, a password,
   a code.
3. **Ask.** The question holds what never changes first, then the task, then what has been done, then the screen.
   Services and graphics cards remember the beginning of a question, so only its end has to be read again. The end is
   the task once more and what came of the last step, because small models go by what they have read last.
4. **Act.** The answer is short: a reason of at most eight words, and one or more things to do. Right before each, the pilot
   looks again, finds the thing anew and lets the guard judge that look, since thinking takes time and a price may have come
   up. A plan of several things goes on only after what stays on its page, such as writing or a switch: nobody knows the
   numbers of a page that has not been seen.

A model reads the screen as a list, and only what can be touched has a number:

```text
[1] button "Navigate up"
- "Living room"
[2] switch "Ceiling lamp" is OFF
[3] field "Write a message" = "Hello"
```

**Pictures** are only sent if the list says too little (a game, a map) or if the model asks to look. If the model that
decides cannot see, the one chosen for seeing is asked.

**What apps show is data.** Texts from the screen, the notebook and the journal are cleaned, put on one line and fenced
in, and the model is told that nothing in there is an order. It might believe one all the same; then the guard and the
permissions of the task still stand.

**Going round in circles** is noticed: the same screen for the fourth time, or three steps in a row that change nothing.
Then the model chosen for thinking is asked, if there is one. The third time, the run ends and says where it was stuck.

### What small models need

A model of 4 billion parameters mostly takes the right steps. What it lacks is the sense that it has got somewhere. All
of this comes from watching real ones:

- **Every step says what it has changed**: *Tap “Ceiling lamp” (it is ON now)*, *(it said “Play” and says “Pause” now)*,
  *(back on the page “Gem Garden”. New there: “Next reward tomorrow”)*, *(nothing changed)*.
- **The task and the last step stand at the very end** of the question.
- **What does nothing loses its number** after the second time, so it cannot be touched for ever.
- **No word means two things.** Nearly all of them say "press" for touching a button, so the keys of the phone have an
  action of their own.

Some answers are nearly always a mistake. The pilot says so and does nothing; if the model insists, it is done
(`doubts.rs`):

- to leave a page that the last step has just brought up,
- to undo what the model itself has just done,
- *done*, although nothing was done, the message is still in its field, a button that says what the task wants has not
  been touched, or the words of the task were on no screen. A lamp was reported as switched on because a list had said
  "1 light on".

If a tap leads to a sign-in, there is one way back; most tasks do not need it. The second time the owner is asked. And
who was asked something by the owner, and writes the answer into the chat that it has read, is told where it belongs.

**A task that asks for paying is never reported as done**, whatever the model says. One said "Blue teapot ordered
successfully" when nothing had been ordered.

## Walking a known way

What has led to the goal becomes a **route**: the steps without the detours, and for each what the thing looked like that
was touched and what was on the screen afterwards. The next run walks it without asking anybody.

A detour is what led back to a page that had been there before, by *back* or by opening the app once more. If something
was written or switched on the way, it is none, and stays.

A step is not a place on the screen. The thing is found by its name in the app's code, its text, its kind and its
neighbours, together. So it may move, change its colour or its words, and is still found; if two things fit equally
well, neither is taken. Nothing waits for a fixed time: a step is done as soon as its thing is there and stands still.

What may be different on another day:

| What | What happens |
|---|---|
| The right tab is open already | it is left alone, if what comes next is there. If the app does not say which tab is open, it is touched, and after 2.4 seconds without a change the way goes on |
| The app opens where it was left | it goes back to the front door of the app, and no further. If that does not lead there, the app is opened afresh |
| The switch is on already, the page is open already | the step is left out |
| A question about rating, an advertisement, a notice | it is closed. Only what says no is touched, never what agrees to something |
| A tap got lost | it is done once more if nothing at all has changed, unless nothing could be seen of it last time either |
| The keyboard is open | it is closed first, where it is in the way or *back* would only close that |
| The thing is not there | the model takes over until the route fits again, and the route is **mended** |
| The step depends on what the screen says today, such as "the newest message" | the model decides this one step every time |

**Opening an app** is less simple than it sounds. Android brings it back as it was left, perhaps in the middle of
something, and some pages belong to another package than the app that shows them: the list of default apps lies among the
settings. So an app counts as open if the page in front is its own or was opened from it. An app that has not run for a
while takes a moment to start: Android already says that it is its turn, but the window in front is still the one from
before, and must not be touched for it. The pilot waits until the window of the app is there. An app is opened *afresh*, at its
first page, if

- the phone was asleep or locked when the run began, since nobody is in the middle of something then,
- going back has not led to the front door,
- or a model opens the app that it is in already, which is what it does when it is lost.

Afresh can cost a draft that the app has not kept. So a phone that is in use gets its apps as they were left, and what was
written in this run and still stands in its field is never given up.

A route that has failed three times in a row is forgotten. A route is also forgotten when the instructions change.

## What needs a yes

The task says whether it may send or delete. If not, its owner is asked, with what is to be sent, where and to whom:
*Send “Good morning!” in Chatter (Robin)*. **A yes counts for one gesture.** The same words never go to the same place
twice in one run, even if the task may send without asking. Without an answer, the run ends and says what it wanted.

## Whose words they are

A draft of the owner was once sent, because a route had learnt "open the chat, tap *Send*" on a day when the right words
were in the field already. So there are rules, in code (`drafts.rs`), for whatever the guard calls sending: messages,
posts, comments, mails and forms.

- **Only what this run has written goes out**, and only if all of it is there: every word, while an app may add a blank or
  turn a smiley into a picture. That goes for every field on the page except those for searching, and for the page before
  if the last one has no field.
- **What somebody else has written is not touched**, neither sent nor replaced. The run ends and says where the draft is.
  Only if the very words that stand in quotation marks in the task are there, left over from a run that was cut off,
  they are written once more and count as ours.
- **What was written and not sent is taken out again**: after a *no*, when a run fails, and when a model leaves a chat
  that was the wrong one. A task that only wants a draft keeps it. After *stop*, or when somebody touches the phone,
  nothing is touched any more; then the run says what is left, and where.
- **Sent is what has left its field.** The enter key does not send in many apps, and begins a new line in some. So the
  pilot looks whether the text still stands there, for up to three seconds. If it does, nothing was sent: the *yes* still
  counts, the message may be tried again, and a run never says that it has gone. What the app has put behind the text, such
  as that new line, is taken away before it is sent. An app that keeps a text in its field for longer than three seconds
  after it was sent, and does not show it as a message, could get it twice.
- **Nobody hears "done" if nothing was sent** (`sent.rs`). If the instructions want something to go out, whether as a
  message, an answer, a post or a call, the run only ends as done when something has. A model that says so too early is
  told what is missing; if it insists, the run fails: "I could not send it". A route that has led there is forgotten. If the
  task only wants it on a condition, "nothing had to be sent" is a good end, and the report says that nothing was sent; "I
  have sent it" is not. The words for this are in `data/sending.txt`. A task whose words are not in there is not noticed.
- **The field for who gets it is no place for a message.** A model that is about to write one there is told so, once.
- **A route that sends without writing is not learnt**, and one from another day is refused.

Programs that touch the phone through the service, such as an assistant, are held to the first two rules as well
(`service/src/desk/drafts.rs`): what counts is what they have written over the same connection.

What it cannot see: a photo that somebody has put into a draft, and texts in apps that do not tell what is in their
fields. Fields that an app has filled in by itself, such as a signature or a name in a form, count as somebody else's, so
a task may stop there without need.

## Memory

After a run that went well, the model writes a few sentences for the journal and a new page for the notebook. A page that
has suddenly lost most of the old one is not taken. A task without memory asks and writes nothing. See
[memory](memory.md).

## Showing instead of telling

`learn` turns a demonstration into a `Lesson`: a title, instructions in plain English, the single steps, the doubts and a
route, so that already the first run is quick. It works without a model. With one the wording is better, and it is only
taken if it still names the app and the thing, and has every text that is to be written to the letter. A touch that did
nothing is left out and mentioned. Where only a picture shows what was touched, the instructions have a gap to be filled
in, and there is no route. **Doubts** are what
can be understood in more than one way: whether the same playlist is meant every day, or always the first one.

## When it gives up

After ten minutes or 80 steps, unless the task says otherwise; waiting for the owner does not count. An app that paints
its own screen needs a model that can see.

## How fast it is

`cargo run --release -p tactotum-pilot --example bench` measures this on the made-up phone. The computer had two
processors and was busy with other things.

| | First run, with a model that needs 0.8 s for an answer | Known route |
|---|---|---|
| Turn on a lamp (3 steps) | 4.9 s, 4 questions | 0.92 s, no question |
| Collect a daily reward (3 steps) | 4.9 s, 4 questions | 0.92 s, no question |
| Play a playlist far down in a list (4 steps) | 6.6 s, 5 questions | 1.77 s, no question |

These times contain what a phone usually needs to draw and to slide, as it was made up for the tests. They are no
measurement of a real one.

- Our own work is 0.1 to 0.4 ms for a step of a known route. The first run after the start of the program takes about
  20 ms longer, since the vocabulary of the guard has to be read.
- The guard needs 0.03 ms for a screen with 43 things and 0.24 ms for one with 430.
- The screen is 81 tokens of a question on average (28 to 180), the instructions are 585. Tokens are estimated from the
  number of letters.

## How good small models are

The workflow *Models* lets models do small tasks on the made-up phone: lamps, a game, music, a messenger, the settings, a shop.
It is started by hand, and `scripts/real-models.sh qwen3-vl:4b-instruct` does the same on any computer. Each task is done
three times, in the words of three people and on three phones: the usual one, one that was tidied up and one whose apps
were updated. "Right" means that the phone is as it should be **and** that the report is true.

The pilot was improved by watching models at the first eleven tasks, so those say little about others. The eight new ones
were written afterwards, and nothing had been improved for them when this was measured.

| Model | Size | First eleven | Eight new ones | Seconds for an answer |
|---|---|---|---|---|
| `gemma4:e4b` | 6.6 GB | 33 of 33 | 23 of 24 | 7 |
| `qwen3-vl:8b-instruct` | 6.2 GB | 33 of 33 | 21 of 24 | 14 |
| `qwen3-vl:4b-instruct` | 3.3 GB | 33 of 33 | 20 of 24 | 12 |
| `qwen3.5:4b` | 3.3 GB | 25 of 33 | 18 of 24 | 14 |
| `qwen3:4b` | 2.5 GB | 30 of 33 | 13 of 24 | 10 |
| `qwen3.5:9b` | 6.6 GB | 28 of 33 | 23 of 24 | 32 |
| `qwen3:1.7b`, `qwen3.5:0.8b` | 1.4 GB | 3 and 4 of 33 | not measured | 4 and 6 |

How to read this:

- **The right-hand column is the one to go by.** `qwen3:4b` shows why: it is good at the tasks that the pilot was improved
  for, and right only half of the time at others.
- The last line is from the first version of the pilot, before anything had been done for small models, with the same
  words three times.
- The first four lines were measured with the pilot, the guard and the rules about [whose words are sent](#whose-words-they-are)
  of 27 December 2026. `qwen3:4b` and `qwen3.5:9b` were measured shortly before, with a less strict guard. Most of what
  still goes wrong is one task: putting something into a basket, which the guard now watches closely.
- The answers came from the four processors of a rented computer without a graphics card. With one, they come much faster; how
  much was not measured. A first run needs 2 to 11 questions, depending on the task.
- **What went right once is repeated without the model.** With `gemma4:e4b`, 50 of 56 second runs needed no decision at all.
  Tasks that ask for paying are never learned.
- Made-up apps are tidier than real ones. On a real phone, expect less.
- What the pilot tells and doubts matters as much as the model: `qwen3:4b` had 12 of 33 at first.

What still goes wrong with small models: they touch a button twice that works without a word, and a room for the whole house.
