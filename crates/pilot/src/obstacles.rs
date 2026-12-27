//! What stands between a run and its goal: things that can be put aside, and things that only a person can do.

use tactotum_core::{
    screen::{NodeId, Screen, tree::Tree},
    words::comparable,
};

/// What closes something that was not asked for. Only what says no: a run that is not asking a model does not agree
/// to anything.
#[rustfmt::skip]
const CLOSERS: &[&str] = &[
    "close", "×", "✕", "✖", "x", "skip", "skip ad", "skip ads", "not now", "no thanks", "no, thanks", "maybe later", "later",
    "remind me later", "dismiss", "close ad", "close advertisement", "close app", "schließen", "nicht jetzt", "nein danke",
    "nein, danke", "später", "vielleicht später", "überspringen", "fermer", "pas maintenant", "non merci", "plus tard",
    "ignorer", "passer", "cerrar", "ahora no", "no, gracias", "no gracias", "más tarde", "omitir", "fechar", "agora não",
    "não, obrigado", "mais tarde", "pular", "chiudi", "non ora", "no, grazie", "più tardi", "salta", "sluiten", "niet nu",
    "nee bedankt", "later herinneren", "overslaan", "stäng", "inte nu", "nej tack", "hoppa över", "lukk", "ikke nå", "nei takk",
    "hopp over", "luk", "ikke nu", "spring over", "sulje", "ei nyt", "ohita", "zamknij", "nie teraz", "nie, dziękuję", "pomiń",
    "zavřít", "teď ne", "přeskočit", "bezárás", "most nem", "kihagyás", "închide", "nu acum", "omite", "закрыть", "не сейчас",
    "нет, спасибо", "позже", "пропустить", "закрити", "не зараз", "kapat", "şimdi değil", "hayır, teşekkürler", "atla",
    "إغلاق", "ليس الآن", "لا شكرا", "تخطي", "סגור", "לא עכשיו", "דלג", "बंद करें", "अभी नहीं", "tutup", "nanti saja", "lewati",
    "đóng", "để sau", "bỏ qua", "ปิด", "ไม่ใช่ตอนนี้", "ข้าม", "关闭", "以后再说", "暂不", "跳过", "關閉", "以後再說", "略過",
    "閉じる", "後で", "今はしない", "スキップ", "닫기", "나중에", "건너뛰기",
];

/// Parts of the names that makers give to the cross in a corner.
const CLOSER_NAMES: [&str; 8] =
    ["close", "dismiss", "skip", "cancel_ad", "btn_x", "not_now", "no_thanks", "later"];

/// Something that lies over the app and can be put aside, and what to touch for that.
pub fn way_past(tree: &Tree<'_>) -> Option<NodeId> {
    let screen = tree.screen();
    let things = screen.iter().filter(|(_, node)| node.touchable() && node.enabled && !node.editable);
    let things: Vec<NodeId> = things.map(|(id, _)| id).collect();
    let says_no = |id: &&NodeId| {
        let texts = tree.texts(**id);
        // A row that has "later" among other things in it is no button.
        texts.len() <= 2 && texts.iter().any(|text| CLOSERS.contains(&comparable(text).as_str()))
    };
    let named = |id: &&NodeId| {
        tree.node(**id).is_some_and(|node| {
            let name = node.short_name().to_lowercase();
            node.says().is_empty() && CLOSER_NAMES.iter().any(|part| name.contains(part))
        })
    };
    // On a page with many things a "skip" may be a part of the app.
    let is_small = things.len() <= 6;
    things.iter().find(says_no).or_else(|| things.iter().find(named)).copied().filter(|_| is_small)
}

/// The app is still busy.
pub fn is_loading(screen: &Screen) -> bool {
    let turning =
        screen.nodes.iter().any(|node| node.class.contains("ProgressBar") && node.says().is_empty());
    let words = screen.nodes.iter().filter(|node| !node.says().is_empty()).count();
    // A bar that shows how far a song has got is no sign of loading.
    turning && words <= 4
}

/// The list says nothing at all. Either the app paints everything itself, or its window is there before what is in it.
pub fn is_blank(screen: &Screen) -> bool {
    !screen.nodes.iter().any(|node| node.touchable() || !node.says().is_empty())
}

/// The phone is locked, so nothing can be done.
pub fn is_locked(screen: &Screen) -> bool {
    screen.package == "com.android.systemui" && screen.activity.contains("Keyguard")
}

const CAPTCHAS: &[&str] = &[
    "i'm not a robot",
    "i’m not a robot",
    "recaptcha",
    "hcaptcha",
    "verify you are human",
    "verify you're human",
    "confirm you are human",
    "select all images",
    "press and hold to",
    "ich bin kein roboter",
    "je ne suis pas un robot",
    "no soy un robot",
    "não sou um robô",
    "non sono un robot",
    "ik ben geen robot",
    "nie jestem robotem",
    "я не робот",
    "ben robot değilim",
    "我不是机器人",
    "我不是機器人",
    "私はロボットではありません",
    "로봇이 아닙니다",
];

const CODES: &[&str] = &[
    "verification code",
    "enter the code",
    "enter code",
    "one-time code",
    "one-time password",
    "6-digit code",
    "two-factor",
    "2-step verification",
    "authenticator app",
    "bestätigungscode",
    "code de vérification",
    "código de verificación",
    "código de verificação",
    "codice di verifica",
    "verificatiecode",
    "kod weryfikacyjny",
    "код подтверждения",
    "doğrulama kodu",
    "验证码",
    "驗證碼",
    "確認コード",
    "認証コード",
    "인증번호",
    "otp",
];

/// What only a person can do on this screen, in words for people. A run ends there.
pub fn needs_a_person(screen: &Screen) -> Option<String> {
    let says = |phrases: &[&str], longest: usize| {
        screen.nodes.iter().flat_map(|node| [&node.text, &node.description, &node.hint]).any(|text| {
            let text = text.trim().to_lowercase();
            // A sentence about codes in a message is no request for one.
            text.chars().count() <= longest && phrases.iter().any(|phrase| text.contains(phrase))
        })
    };
    if says(CAPTCHAS, 80) {
        return Some("The app wants to know that it is used by a person.".into());
    }
    let fields = || screen.nodes.iter().filter(|node| node.editable);
    if fields().any(|node| node.password) {
        return Some("The app wants a password.".into());
    }
    let asks_for_code = || says(CODES, 90) && fields().count() >= 1 && fields().count() <= 8;
    let number = |text: &str| CODES.iter().any(|phrase| text.to_lowercase().contains(phrase));
    let code_field =
        fields().any(|node| number(&node.hint) || number(&node.description) || node.name.contains("otp"));
    // In a messenger there is always a field, and somebody may well write about codes.
    if code_field || asks_for_code() && fields().all(|node| node.hint.is_empty() || number(&node.hint)) {
        return Some("The app wants a code that was sent to you.".into());
    }
    None
}
