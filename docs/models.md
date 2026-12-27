# Models

`tactotum-models` turns what the settings say into something that can be asked. The pilot only knows the port
`core::ports::Model`.

| Provider | Asked through | Held to the schema by | Thinking | Pictures up to |
|---|---|---|---|---|
| Ollama | `/api/chat` | `format` | off (`think: false`) | 1120 pixels |
| OpenAI-compatible | `/chat/completions` | `response_format: json_schema` | off, or as little as possible | 1536 (GPT), 1120 |
| Anthropic | `/v1/messages` | `output_config.format` | `effort: low` | 1568, and 1.19 megapixels |
| Gemini | `:generateContent` | `responseJsonSchema` | `minimal` | 1280 |

## Which one

For Ollama on a graphics card with 6 to 12 GB: `gemma4:e4b` did best, and `qwen3-vl:4b-instruct` is the smallest that is of
use. Both can see pictures. Two models below 2 billion parameters got nearly nothing right: they take the right steps and do
not notice that they have arrived. [The pilot's page](pilot.md#how-good-small-models-are) has the figures. The large models of Anthropic,
OpenAI and Google were not measured.

## What they have in common

- **Quick answers.** Thinking is switched off where that is possible. The instructions come first and never change, then
  the task, then what was done, then the screen, so that a service or a graphics card that remembers the beginning of
  a question has to read only the end of it. At Anthropic these parts are marked; the others notice it themselves.
- **Manners** (`manners.rs`). Servers that speak the same language differ in what they accept. We ask for the best and
  take what we get: if a server complains about a parameter, the next best way is tried and remembered. Nothing has to
  be configured for that.
- **Sense** (`lenient.rs`, `schema.rs`). JSON in a fence, with a comma too many or without its end is read all the same.
  An answer that does not fit the schema is asked for once more, with what was wrong. After that it is an error.
- **Politeness**. A busy service is asked once more, after the time that it names, if that is no more than 20 seconds.
- **Keys** are sent in a header and are never part of an address, an error or a log. No redirection is followed, since the
  key would go along.
- **Only this computer.** With this setting there is no client that could reach another computer. Addresses other than
  loopback are refused, no proxy is used, and neither are the models that Ollama passes on to its own computers
  (`…:cloud`).

## Places in pictures

Models say where something is in one of two ways, and none of them says which (`family.rs`):

| Family | Says |
|---|---|
| Qwen3-VL and newer Qwen, Gemini, Gemma, GLM, InternVL | thousandths of the width and the height |
| Claude, GPT, Qwen2.5-VL | pixels of the picture that they were given |

Pixels only fit if the service does not shrink the picture first. Therefore `Abilities` says how large a picture may be,
and the phone makes it that size; nothing is scaled on the laptop.

## Trying a model

`try_model` warms a model up, measures an addition, and shows it a red disc. What a service or a name promises is not
taken for granted: `sees` is only true if the disc was seen.

## Adding a service

Most speak OpenAI's language already. For another one, write a `Dialect` (four methods), add it to `Connector::model` and
`Connector::list`, and add its answers to `tests/services.rs`, where a small web server plays all of them.
