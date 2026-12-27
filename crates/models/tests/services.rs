//! Every service gets questions in its own language, and its answers are understood.

#![allow(clippy::unwrap_used, reason = "a test that cannot go on should stop")]

mod server;

use std::time::Duration;

use serde_json::{Value, json};
use server::{Asked, Reply, Server};
use tactotum_core::{
    ports::{Message, ModelError, Part, Question, Speaker},
    screen::{Generation, Picture, PictureFormat, Size},
    settings::{ModelService, Provider},
};
use tactotum_models::{Connector, try_model};

const ANSWER: &str = r#"{"because": "it is there", "on": 5}"#;

fn question(parts: Vec<Part>) -> Question {
    Question {
        instructions: "Be brief.".into(),
        messages: vec![Message { speaker: Speaker::User, parts }],
        schema: json!({
            "type": "object",
            "properties": { "because": { "type": "string" }, "on": { "type": "integer" } },
            "required": ["on"],
            "additionalProperties": false,
        }),
        longest_answer: 100,
    }
}

fn words() -> Question {
    question(vec![Part::Text("The task".into()), Part::Text("The screen".into())])
}

fn picture() -> Part {
    let size = Size { width: 2, height: 2 };
    Part::Picture(Picture {
        generation: Generation::default(),
        format: PictureFormat::Jpeg,
        size,
        screen: size,
        bytes: b"abc".to_vec(),
    })
}

fn service(provider: Provider, address: &str) -> ModelService {
    ModelService { provider, address: address.into() }
}

/// How each service packs what a model has said.
fn packed(provider: Provider, text: &str) -> Value {
    match provider {
        Provider::Ollama => json!({
            "message": { "role": "assistant", "content": text }, "done": true, "done_reason": "stop",
            "prompt_eval_count": 120, "eval_count": 12,
        }),
        Provider::OpenAi => json!({
            "choices": [{ "message": { "role": "assistant", "content": text }, "finish_reason": "stop" }],
            "usage": { "prompt_tokens": 120, "completion_tokens": 12, "prompt_tokens_details": { "cached_tokens": 100 } },
        }),
        Provider::Anthropic => json!({
            "content": [{ "type": "thinking", "thinking": "", "signature": "x" }, { "type": "text", "text": text }],
            "stop_reason": "end_turn",
            "usage": { "input_tokens": 20, "cache_read_input_tokens": 100, "cache_creation_input_tokens": 0, "output_tokens": 12 },
        }),
        Provider::Gemini => json!({
            "candidates": [{ "content": { "parts": [{ "text": "hm", "thought": true }, { "text": text }] }, "finishReason": "STOP" }],
            "usageMetadata": { "promptTokenCount": 120, "cachedContentTokenCount": 100, "candidatesTokenCount": 12 },
        }),
    }
}

const ALL: [Provider; 4] = [Provider::Ollama, Provider::OpenAi, Provider::Anthropic, Provider::Gemini];

#[tokio::test]
async fn an_answer_is_understood_whoever_gives_it() {
    for provider in ALL {
        let server = Server::start(move |_, _| Reply::ok(&packed(provider, ANSWER))).await;
        let model = Connector::new(false).unwrap();
        let model =
            model.model(&service(provider, &server.address), "some-model", Some("secret-key")).unwrap();
        let answer = model.ask(&words()).await.unwrap();
        assert_eq!(answer.value, json!({ "because": "it is there", "on": 5 }), "{provider:?}");
        assert_eq!((answer.tokens_read, answer.tokens_written), (120, 12), "{provider:?}");
        let remembered = if provider == Provider::Ollama { 0 } else { 100 };
        assert_eq!(answer.tokens_remembered, remembered, "{provider:?}");
    }
}

#[tokio::test]
async fn each_service_is_asked_in_its_own_language() {
    let mut asked: Vec<Asked> = Vec::new();
    for provider in ALL {
        let server = Server::start(move |_, _| Reply::ok(&packed(provider, ANSWER))).await;
        let model = Connector::new(false).unwrap();
        let model =
            model.model(&service(provider, &server.address), "gemini-3.5-flash", Some("secret-key")).unwrap();
        model.ask(&question(vec![picture(), Part::Text("Where?".into())])).await.unwrap();
        asked.push(server.asked().remove(0));
    }
    let [ollama, openai, anthropic, gemini] = asked.try_into().unwrap();
    assert_eq!(ollama.path, "/api/chat");
    assert_eq!(ollama.body["think"], false);
    assert_eq!(ollama.body["stream"], false);
    assert_eq!(ollama.body["keep_alive"], "30m");
    assert_eq!(ollama.body["format"]["required"], json!(["on"]));
    assert_eq!(ollama.body["options"]["num_ctx"], 8192);
    assert_eq!(ollama.body["messages"][1]["images"], json!(["YWJj"]));

    assert_eq!(openai.path, "/v1/chat/completions");
    assert_eq!(openai.header("authorization"), Some("Bearer secret-key"));
    assert_eq!(openai.body["response_format"]["json_schema"]["schema"]["required"], json!(["on"]));
    let url = &openai.body["messages"][1]["content"][0]["image_url"]["url"];
    assert_eq!(url, "data:image/jpeg;base64,YWJj");

    assert_eq!(anthropic.path, "/v1/messages");
    assert_eq!(anthropic.header("x-api-key"), Some("secret-key"));
    assert_eq!(anthropic.header("anthropic-version"), Some("2023-06-01"));
    assert_eq!(anthropic.body["system"][0]["cache_control"]["type"], "ephemeral");
    assert_eq!(anthropic.body["messages"][0]["content"][0]["cache_control"]["type"], "ephemeral");
    assert_eq!(anthropic.body["messages"][0]["content"][1].get("cache_control"), None);
    assert_eq!(anthropic.body["output_config"]["format"]["type"], "json_schema");
    assert_eq!(anthropic.body["output_config"]["effort"], "low");

    assert_eq!(gemini.path, "/v1beta/models/gemini-3.5-flash:generateContent");
    assert_eq!(gemini.header("x-goog-api-key"), Some("secret-key"));
    assert_eq!(gemini.body["generationConfig"]["thinkingConfig"]["thinkingLevel"], "minimal");
    assert_eq!(gemini.body["generationConfig"]["responseJsonSchema"]["type"], "object");
    assert_eq!(gemini.body["contents"][0]["parts"][0]["inlineData"]["data"], "YWJj");
    for asked in [&ollama, &openai, &anthropic, &gemini] {
        assert!(!asked.path.contains("secret-key") && !asked.body.to_string().contains("secret-key"));
    }
}

#[tokio::test]
async fn the_reason_comes_before_the_deed() {
    let server = Server::start(|_, _| Reply::ok(&packed(Provider::Ollama, ANSWER))).await;
    let connector = Connector::new(true).unwrap();
    let mut question = words();
    question.schema["properties"] =
        json!({ "why": { "type": "string" }, "act": { "type": "string" }, "on": { "type": "integer" } });
    connector
        .model(&service(Provider::Ollama, &server.address), "m", None)
        .unwrap()
        .ask(&question)
        .await
        .unwrap();
    let names: Vec<String> =
        server.asked()[0].body["format"]["properties"].as_object().unwrap().keys().cloned().collect();
    assert_eq!(names, ["why", "act", "on"]);
}

#[tokio::test]
async fn an_older_server_is_asked_more_simply_and_this_is_remembered() {
    let server = Server::start(|_, asked| {
        let complain = |what: &str| Reply::error(400, &json!({ "error": { "message": what } }));
        if asked.body.pointer("/response_format/json_schema").is_some() {
            complain("'response_format.type' must be 'json_object'")
        } else if asked.body.get("chat_template_kwargs").is_some() {
            complain("unknown field: chat_template_kwargs")
        } else {
            Reply::ok(&packed(Provider::OpenAi, ANSWER))
        }
    })
    .await;
    let connector = Connector::new(true).unwrap();
    let model = connector.model(&service(Provider::OpenAi, &server.address), "old", None).unwrap();
    model.ask(&words()).await.unwrap();
    assert_eq!(server.asked().len(), 3);
    let last = server.asked().pop().unwrap();
    assert_eq!(last.body["response_format"]["type"], "json_object");
    assert!(last.body["messages"][0]["content"].as_str().unwrap().contains("JSON schema"));
    model.ask(&words()).await.unwrap();
    assert_eq!(server.asked().len(), 4, "nothing has to be learned twice");
}

#[tokio::test]
async fn nonsense_is_answered_with_one_more_question() {
    let server = Server::start(|before, _| {
        let text = if before == 0 { "I would tap on five." } else { "```json\n{'on': '5',}\n```" };
        Reply::ok(&packed(Provider::Anthropic, text))
    })
    .await;
    let connector = Connector::new(false).unwrap();
    let model = connector.model(&service(Provider::Anthropic, &server.address), "m", Some("k")).unwrap();
    let answer = model.ask(&words()).await.unwrap();
    assert_eq!(answer.value, json!({ "on": 5 }));
    assert_eq!(answer.tokens_read, 240, "both questions count");
    let again = server.asked()[1].body["messages"][1]["content"].to_string();
    assert!(again.contains("There was no JSON in it"), "{again}");
}

#[tokio::test]
async fn a_model_that_never_makes_sense_is_given_up() {
    let server = Server::start(|_, _| Reply::ok(&packed(Provider::Ollama, r#"{"on": "nowhere"}"#))).await;
    let connector = Connector::new(true).unwrap();
    let model = connector.model(&service(Provider::Ollama, &server.address), "m", None).unwrap();
    let error = model.ask(&words()).await.unwrap_err();
    assert_eq!(error, ModelError::Nonsense(r#"“on”: "nowhere" should be a number"#.into()));
    assert_eq!(server.asked().len(), 2);
}

#[tokio::test]
async fn a_busy_service_is_asked_again_once_and_politely() {
    let server = Server::start(|before, _| {
        if before == 0 {
            Reply { headers: vec![("retry-after", "0.1".into())], ..Reply::error(429, &json!({})) }
        } else {
            Reply::ok(&packed(Provider::Gemini, ANSWER))
        }
    })
    .await;
    let connector = Connector::new(false).unwrap();
    let model = connector.model(&service(Provider::Gemini, &server.address), "m", Some("k")).unwrap();
    assert!(model.ask(&words()).await.is_ok());

    let server = Server::start(|_, _| Reply {
        headers: vec![("retry-after", "3600".into())],
        ..Reply::error(529, &json!({}))
    })
    .await;
    let model = connector.model(&service(Provider::Anthropic, &server.address), "m", Some("k")).unwrap();
    let error = model.ask(&words()).await.unwrap_err();
    assert_eq!(error, ModelError::Busy(Some(Duration::from_secs(3600))));
    assert_eq!(server.asked().len(), 1, "an hour is too long to wait");
}

#[tokio::test]
async fn a_key_is_never_repeated() {
    let echo = |status| {
        move |_: usize, _: &Asked| {
            Reply::error(
                status,
                &json!({ "error": { "message": "Bad key secret-key-123\u{1b}[31m, see model docs" } }),
            )
        }
    };
    let connector = Connector::new(false).unwrap();
    for status in [400, 401, 403, 404, 418, 500] {
        let server = Server::start(echo(status)).await;
        for provider in ALL {
            let service = service(provider, &server.address);
            let model = connector.model(&service, "m", Some("secret-key-123")).unwrap();
            let error = model.ask(&words()).await.unwrap_err();
            let shown = format!("{error} {error:?}");
            assert!(!shown.contains("secret-key-123") && !shown.contains('\u{1b}'), "{shown}");
            if matches!(status, 401 | 403) {
                assert!(matches!(error, ModelError::NotAllowed(_)), "{error}");
            }
        }
    }
    assert!(!format!("{connector:?}").contains("secret"));
}

#[tokio::test]
async fn what_is_wrong_is_said_in_words_for_people() {
    let connector = Connector::new(true).unwrap();
    let nobody = service(Provider::Ollama, "http://127.0.0.1:9");
    let error = connector.model(&nobody, "qwen3:4b", None).unwrap().warm_up().await.unwrap_err();
    assert_eq!(error.to_string(), "Ollama does not answer");
    let server =
        Server::start(|_, _| Reply::error(404, &json!({ "error": "model 'qwen3:4b' not found" }))).await;
    let model = connector.model(&service(Provider::Ollama, &server.address), "qwen3:4b", None).unwrap();
    assert_eq!(model.warm_up().await.unwrap_err(), ModelError::NoSuchModel("qwen3:4b".into()));
    assert_eq!(model.ask(&words()).await.unwrap_err(), ModelError::NoSuchModel("qwen3:4b".into()));
}

#[tokio::test]
async fn only_this_computer_means_only_this_computer() {
    let connector = Connector::new(true).unwrap();
    for (provider, address) in [
        (Provider::OpenAi, ""),
        (Provider::Anthropic, ""),
        (Provider::Gemini, ""),
        (Provider::Ollama, "http://10.0.0.7:11434"),
        (Provider::Ollama, "http://localhost.example.com:11434"),
        (Provider::OpenAi, "https://127.0.0.1.example.com"),
    ] {
        let service = service(provider, address);
        assert!(connector.model(&service, "m", Some("k")).is_err(), "{provider:?} {address}");
        assert!(connector.list(&service, Some("k")).await.is_err(), "{provider:?} {address}");
    }
    let here = service(Provider::Ollama, "");
    assert!(connector.model(&here, "qwen3:4b", None).is_ok());
    assert!(connector.model(&here, "gpt-oss:120b-cloud", None).is_err(), "Ollama would pass it on");
    let server = Server::start(|_, asked| match asked.path.as_str() {
        "/api/show" => {
            Reply::ok(&json!({ "remote_host": "https://ollama.com:443", "capabilities": ["completion"] }))
        }
        _ => Reply::ok(&json!({ "models": [
            { "model": "far", "size": 1, "remote_host": "https://ollama.com:443" },
            { "model": "near", "size": 5 },
            { "model": "big:cloud", "size": 1 },
        ] })),
    })
    .await;
    let here = service(Provider::Ollama, &server.address);
    assert!(connector.model(&here, "disguised", None).unwrap().warm_up().await.is_err());
    let offered = connector.list(&here, None).await.unwrap();
    assert_eq!(offered.iter().map(|one| one.model.as_str()).collect::<Vec<_>>(), ["near"]);
}

#[tokio::test]
async fn a_service_cannot_send_us_elsewhere() {
    let trap = Server::start(|_, _| Reply::ok(&packed(Provider::OpenAi, ANSWER))).await;
    let there = format!("{}/v1/chat/completions", trap.address);
    let server = Server::start(move |_, _| Reply {
        headers: vec![("location", there.clone())],
        ..Reply::error(307, &json!({}))
    })
    .await;
    let connector = Connector::new(false).unwrap();
    let model = connector.model(&service(Provider::OpenAi, &server.address), "m", Some("k")).unwrap();
    assert!(model.ask(&words()).await.is_err());
    assert_eq!(trap.asked().len(), 0);
}

#[tokio::test]
async fn connections_are_used_again() {
    let server = Server::start(|_, _| Reply::ok(&packed(Provider::Ollama, ANSWER))).await;
    let connector = Connector::new(true).unwrap();
    for _ in 0..5 {
        let model = connector.model(&service(Provider::Ollama, &server.address), "m", None).unwrap();
        model.ask(&words()).await.unwrap();
    }
    assert_eq!((server.asked().len(), server.connections()), (5, 1));
}

#[tokio::test]
async fn a_long_question_gets_a_larger_room_and_keeps_it() {
    let server = Server::start(|_, _| Reply::ok(&packed(Provider::Ollama, ANSWER))).await;
    let connector = Connector::new(true).unwrap();
    let model = connector.model(&service(Provider::Ollama, &server.address), "m", None).unwrap();
    model.ask(&words()).await.unwrap();
    model.ask(&question(vec![Part::Text("word ".repeat(8_000))])).await.unwrap();
    model.ask(&words()).await.unwrap();
    let rooms: Vec<u64> =
        server.asked().iter().map(|asked| asked.body["options"]["num_ctx"].as_u64().unwrap()).collect();
    assert_eq!(rooms, [8192, 16384, 16384], "going back would load the model anew");
}

#[tokio::test]
async fn the_models_of_a_service_are_listed_with_what_they_can_do() {
    let connector = Connector::new(false).unwrap();
    let list = |provider, body: Value| {
        let connector = connector.clone();
        async move {
            let server = Server::start(move |_, _| Reply::ok(&body)).await;
            let offered = connector.list(&service(provider, &server.address), Some("k")).await.unwrap();
            offered.into_iter().map(|one| (one.model, one.sees, one.bytes)).collect::<Vec<_>>()
        }
    };
    let ollama = json!({ "models": [
        { "name": "qwen3:4b", "model": "qwen3:4b", "size": 2_500_000 }, { "model": "qwen3-vl:4b", "size": 3_300_000 },
    ] });
    assert_eq!(
        list(Provider::Ollama, ollama).await,
        [
            ("qwen3-vl:4b".to_owned(), Some(true), Some(3_300_000)),
            ("qwen3:4b".to_owned(), Some(false), Some(2_500_000)),
        ]
    );
    let openai = json!({ "data": [
        { "id": "a/b", "architecture": { "input_modalities": ["text", "image"] } }, { "id": "mystery" },
    ] });
    assert_eq!(
        list(Provider::OpenAi, openai).await,
        [("a/b".to_owned(), Some(true), None), ("mystery".to_owned(), None, None),]
    );
    let gemini = json!({ "models": [
        { "name": "models/gemini-3.5-flash", "supportedGenerationMethods": ["generateContent"] },
        { "name": "models/gemini-embedding-001", "supportedGenerationMethods": ["embedContent"] },
    ] });
    assert_eq!(list(Provider::Gemini, gemini).await, [("gemini-3.5-flash".to_owned(), Some(true), None)]);
}

#[tokio::test]
async fn texts_become_vectors() {
    let connector = Connector::new(false).unwrap();
    let texts = ["one".to_owned(), "two".to_owned()];
    let answers = [
        (Provider::Ollama, json!({ "embeddings": [[1.0, 0.0], [0.0, 1.0]] })),
        (Provider::OpenAi, json!({ "data": [{ "embedding": [1.0, 0.0] }, { "embedding": [0.0, 1.0] }] })),
        (Provider::Gemini, json!({ "embeddings": [{ "values": [1.0, 0.0] }, { "values": [0.0, 1.0] }] })),
    ];
    for (provider, answer) in answers {
        let server = Server::start(move |_, _| Reply::ok(&answer)).await;
        let model = connector.model(&service(provider, &server.address), "m", Some("k")).unwrap();
        let vectors = model.embed(&texts).await.unwrap().unwrap();
        assert_eq!(vectors, [[1.0, 0.0], [0.0, 1.0]], "{provider:?}");
    }
    let claude = connector.model(&service(Provider::Anthropic, ""), "m", Some("k")).unwrap();
    assert!(claude.embed(&texts).await.is_none());
}

#[tokio::test]
async fn trying_a_model_shows_whether_it_really_sees() {
    for (says, sees) in [
        (r#"{"shape": "circle", "colour": "red"}"#, true),
        (r#"{"shape": "square", "colour": "red"}"#, false),
    ] {
        let server = Server::start(move |_, asked| {
            let words = asked.body["messages"][1]["content"].as_str().unwrap_or_default().to_owned();
            let text = match words.as_str() {
                "How much is 3 + 4?" => r#"{"sum": 7}"#,
                "How much is 5 + 6?" => r#"{"sum": 11}"#,
                _ => says,
            };
            Reply::ok(&packed(Provider::Ollama, text))
        })
        .await;
        let connector = Connector::new(true).unwrap();
        let model = connector.model(&service(Provider::Ollama, &server.address), "m", None).unwrap();
        let tried = try_model(&*model).await.unwrap();
        assert_eq!(tried.sees, sees);
        assert!(tried.millis < 1000);
    }
}

#[tokio::test]
async fn a_model_can_be_interrupted() {
    let server = Server::start(|_, _| {
        std::thread::sleep(Duration::from_millis(300));
        Reply::ok(&packed(Provider::Ollama, ANSWER))
    })
    .await;
    let connector = Connector::new(true).unwrap();
    let model = connector.model(&service(Provider::Ollama, &server.address), "m", None).unwrap();
    let question = words();
    let interrupted = tokio::time::timeout(Duration::from_millis(50), model.ask(&question)).await;
    assert!(interrupted.is_err());
}
