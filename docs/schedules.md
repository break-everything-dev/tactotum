# Schedules

You write when a task is due in plain English. Tactotum answers with the same in its own words and with the next few
times, so you see at once whether it has understood you:

```console
$ tactotum when "weekdays at half past 7"
Every weekday at 07:30.
Next: tomorrow at 07:30, then Tuesday at 07:30, Wednesday at 07:30.
```

`tactotum when` changes nothing. The window shows the same while you type.

## What you can write

Beside it is what it means, read on Sunday, 27 December 2026, at 10:20.

| You write | It means |
|---|---|
| `every day at 7:30 pm` | Every day at 19:30 |
| `9am and 9pm` | Every day at 09:00 and 21:00 |
| `weekdays at 8` | Every weekday at 08:00 |
| `weekends at noon` | Every Saturday and Sunday at 12:00 |
| `every Monday, Wednesday and Friday at 6:15` | Every Monday, Wednesday and Friday at 06:15 |
| `every day except Sunday at 7` | Every Monday, Tuesday, Wednesday, Thursday, Friday and Saturday at 07:00 |
| `Tuesdays at 7, Saturdays at 10` | Every Tuesday at 07:00; every Saturday at 10:00 |
| `every other Tuesday at noon` | Every other Tuesday at 12:00, from 29 December 2026 |
| `every 3 days at 9` | Every 3 days at 09:00, from 28 December 2026 |
| `on the 1st and 15th of every month at 9` | On the 1st and 15th of every month at 09:00 |
| `on the last Friday of the month at 5pm` | On the last Friday of every month at 17:00 |
| `on the last day of every month at 20:00` | On the last day of every month at 20:00 |
| `every year on 25 December at 8` | Every year on the 25th of December at 08:00 |
| `every 45 minutes between 8 and 22` | Every 45 minutes from 08:00 to 22:00 |
| `every hour on weekdays from 9 to 17` | Every hour from 09:00 to 17:00 on weekdays |
| `tomorrow at 9` | On 28 December 2026 at 09:00 |
| `in 20 minutes` | On 27 December 2026 at 10:40 |
| `on 3 March at 10` | On 3 March 2027 at 10:00 |
| `every day at 9 until 1 April` | Every day at 09:00, until 1 April 2027 |
| `every Monday at 9 starting on 1 February` | Every Monday at 09:00, from 1 February 2027 |

Several schedules for one task are joined with a semicolon or a comma.

## When it has to guess

- **7 is 07:00.** Hours without *am* or *pm* are those of a clock with 24 hours. Tactotum says so each time, because
  you may have meant the evening.
- **Without a day** it is every day. **Without a time** it is 09:00, or 08:00 in the morning and 22:00 tonight.
- **3 March** is meant once, the next one. Say *every year on 3 March* for all of them.
- **The 31st** is left out in months that are too short. *The last day of every month* is always there.

What leaves something open is not guessed at all:

```console
$ tactotum when "every day at 9 or 10"
“or” leaves open which one is meant. Say “and” for both, or name just one.
```

If you have chosen a model, `tactotum when` and `tactotum add --when` ask it what you mean before they give up. It may only
answer with one of the sentences above, which is shown to you and saved in the task, so no model is needed later on.

What counts from today, such as `in 20 minutes` or `every other Tuesday`, is saved in the words of the right column, so that
it still means the same tomorrow. In a file that you write yourself, it counts from the day on which you have changed it.

A schedule follows the clock and the calendar. *When I get home*, *at sunset* and *if it rains* cannot be schedules. But a
condition can stand in the instructions: *Every day at 7*, *“If the weather app says rain, …”*.

## Leaving out, putting off, pausing

```console
$ tactotum skip evening                      # the next time
$ tactotum skip evening 2                    # the next two times
$ tactotum skip evening --today              # whatever is due until midnight
$ tactotum skip evening friday               # whatever is due on that day; “28 December” works as well
$ tactotum skip evening friday at 20:00      # only that one time
$ tactotum later evening 20                  # the next time comes 20 minutes later
$ tactotum unskip evening friday             # do it on Friday after all
$ tactotum unskip evening                    # take all of that back
$ tactotum off evening                       # until you say “on”
$ tactotum pause                             # nothing starts by itself, whichever task it is, until “resume”
$ tactotum pause --until 2 January           # the same until that day begins; “18:00” works as well
```

The notice that comes five minutes before a task has buttons for the same. Changing the schedule of a task takes back what
was said about the old one; changing anything else about it does not.

## When the time has come

- **The laptop was asleep or the phone was away.** The task is made up for if that is possible within two hours
  (`late_minutes`). If it was due several times meanwhile, it still runs once. Later than that, it is left out and you are
  told.
- **Two tasks at the same time** use one phone one after the other.
- **The clocks change.** 07:30 stays 07:30 on the clock at the wall. A time that is left out in spring comes an hour later
  that day, and a time that comes twice in autumn counts once.
- **You travel.** Schedules go by the time zone of the laptop.
- **At most once a minute.** Whatever is due more often than every half hour is not announced.
