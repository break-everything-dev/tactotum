# Memory

Most tasks need none: a lamp is switched on today as it was yesterday. Some go on from where they stopped: a game with
levels, a course with lessons, a plan for the week. Give those a notebook:

```console
$ tactotum change "daily reward" --memory own
```

## Notebook and journal

- The **notebook** is one page that says how things stand: what is known, what is planned next, what has worked. It is
  rewritten after each run that went well, and the model reads all of it before the next one.
- The **journal** gets a few sentences about each run and is never changed. The model reads the last few, and can search
  the older ones.

Both are yours to read and to correct:

```console
$ tactotum notebook                              # which there are
$ tactotum notebook daily-reward                 # read one
$ tactotum notebook daily-reward --edit          # correct it in your editor
$ tactotum notebook daily-reward --versions      # what it said before
$ tactotum notebook daily-reward --restore 1     # go back to that
$ tactotum journal daily-reward level            # what happened, with this word in it
```

A notebook is a Markdown file in `~/.local/share/tactotum/notebooks/`. If you edit it while a run is about to write, your
words are not lost: the earlier versions of the last days are kept, as long as runs are (`keep_days`).

## One notebook for several tasks

Give it a name, and use the name in each of them:

```markdown
---
when: every day at 21:00
memory: garden
---
Look after the garden in Gem Garden. Stick to the plan in the notes.
```

A second task with `memory: garden` that shows you the plan every Sunday reads the same page. The notebook goes when the
last task that uses it is deleted.

## Finding things again

The journal is searched by words, in all their forms: *reward* finds *rewards*. If you name a model for it, it is searched
by meaning as well, and *prize* finds *reward*:

```console
$ tactotum models choose ollama nomic-embed-text --for search
```

All of it stays on this computer. What a model is told about it goes to the service of that model; with Ollama on this
computer, that is nowhere else.

## What does not belong here

Codes, passwords and numbers of cards. Models are told never to write them down, but a page can only be as careful as the
model that writes it. Have a look at it now and then.
