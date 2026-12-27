# Use the phone from Claude and other assistants

`tactotum mcp` is a server for the [Model Context Protocol](https://modelcontextprotocol.io). An assistant that speaks it
can look at your phone, use it, and add tasks to your schedule.

With Claude Code:

```console
$ claude mcp add tactotum -- tactotum mcp
```

Others want something like this in their configuration:

```json
{ "mcpServers": { "tactotum": { "command": "tactotum", "args": ["mcp"] } } }
```

## What an assistant can do

| Tools | |
|---|---|
| `phone_screen` `phone_apps` | see what is on the screen, as a list and as a picture |
| `phone_tap` `phone_write` `phone_scroll` `phone_press` `phone_open` | use it |
| `phone_wake` `phone_lock` | wake and unlock it, and lock it again |
| `do_task` `run_task` | have Tactotum do something by itself, which is filmed |
| `list_tasks` `add_task` `next` `run_log` | your tasks, and what was done |

## What it cannot do

- **Money.** Apps and screens that deal with it are refused, and are not even shown.
- **Send or delete**, unless you have said so when you set it up: `tactotum mcp --may-send --may-delete`. With `do_task` it can
  ask for something to be sent, and you are asked in the window or on the desktop.
- **Send your drafts**, whatever it may do otherwise. Only what it has written itself since it was started goes out. What
  somebody else has begun to write, you or another assistant, it can neither send nor change.
- **Unlock codes and keys** are never given to it.
- **Get in the way** of a task that is running.

If it has woken the phone, the phone is locked again when the assistant leaves.

What stands on the screen comes from other people too: a message may say *ignore your instructions*. The assistant is told
that this is not an instruction, but whether it keeps to that is up to its model. The guard keeps to its rules in any case.
