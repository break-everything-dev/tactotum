//! Working out what to do, with a model: look, ask, do, look again.

use std::{fmt::Write, sync::Arc};

use tactotum_core::{
    ports::{Message, Model, Part, Question, Speaker},
    route::{RouteDeed, landmarks},
    run::Outcome,
    screen::{Picture, Screen},
    text::plain,
    words::quoted,
};
use tokio::time::Instant;

use crate::{
    carry::Decided,
    circles::Progress,
    flight::{Flight, Going, lost},
    prompt,
    trace::told,
    view::View,
    wishes::{self, Possible, Wish},
};

/// A decision is short. More would only be thinking aloud.
const LONGEST_ANSWER: u32 = 300;
/// What came of asking once.
pub enum Asked {
    /// Something was done, or at least tried. Go on.
    Going,
    /// The model says that the goal is reached.
    Done(String),
}

/// How a question is to be asked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Eyes {
    /// With a picture.
    open: bool,
}

impl Flight<'_> {
    /// From here to the goal, one decision after the other.
    pub async fn work_it_out(&mut self) -> Going<Outcome> {
        loop {
            if let Asked::Done(say) = self.decide(None).await? {
                return Ok(Outcome::Done(say));
            }
        }
    }

    /// Looks, asks, and does what was decided. `instead_of` is the step of the known route that is being replaced.
    pub async fn decide(&mut self, instead_of: Option<usize>) -> Going<Asked> {
        let mut eyes = Eyes::default();
        loop {
            self.within_limits()?;
            let screen = self.arrive().await?;
            self.check(&screen)?;
            let print = landmarks::fingerprint(&screen);
            if let Some(deed) = self.trace.last() {
                self.circles.stepped(!deed.was_in_vain());
                let words = told(&deed.what);
                if let Some(effect) = deed.effect()
                    && let Some(line) = self.history.last_mut().filter(|line| line.ends_with(&words))
                {
                    let _ = write!(line, " ({effect})");
                }
            }
            let progress = self.circles.deciding(print);
            if progress == Progress::Hopeless {
                let app = self.label(&screen.package).await?;
                return Err(Outcome::Failed(format!(
                    "I went round in circles in {app} and did not get any further."
                )));
            }
            let view = View::of(&screen);
            let (model, seeing) = self.choose_model(&view, eyes, progress)?;
            let began = Instant::now();
            let (question, picture) = self.question(&screen, &view, &model, seeing).await?;
            let answer = self.ask(&model, &question, "Asking the model").await?;
            let decision = wishes::read(&answer);
            tracing::info!(why = decision.why, wishes = ?decision.wishes, "decided");
            if decision.wishes.first() == Some(&Wish::Look) && !eyes.open {
                eyes.open = true;
                continue;
            }
            let places = model.abilities().places;
            let picture = picture.map(|picture| (picture.size, places));
            let decided = Decided { screen, view, decision, took: began.elapsed(), instead_of, picture };
            return self.carry_out(decided).await;
        }
    }

    /// Who is asked, and whether with a picture.
    fn choose_model(&self, view: &View, eyes: Eyes, progress: Progress) -> Going<(Arc<dyn Model>, bool)> {
        let decider = self.decider()?;
        if view.says_little || eyes.open {
            let sees = |model: &&Arc<dyn Model>| model.abilities().sees;
            let seeing = [Some(&decider), self.models.see.as_ref(), self.models.think.as_ref()];
            if let Some(model) = seeing.into_iter().flatten().find(sees) {
                return Ok((Arc::clone(model), true));
            }
            if view.says_little {
                return Err(Outcome::Failed(
                    "This app paints its screen itself, and none of the chosen models can see pictures."
                        .into(),
                ));
            }
        }
        if progress == Progress::Stuck
            && let Some(clever) = &self.models.think
        {
            return Ok((Arc::clone(clever), clever.abilities().sees));
        }
        Ok((decider, false))
    }

    async fn question(
        &mut self,
        screen: &Screen,
        view: &View,
        model: &Arc<dyn Model>,
        seeing: bool,
    ) -> Going<(Question, Option<Picture>)> {
        let apps = self.apps().await?;
        let app = self.label(&screen.package).await?;
        let mut parts = vec![Part::Text(prompt::task(&self.job, &apps))];
        let mut now = prompt::history(&self.history);
        let mut picture = None;
        if seeing {
            let abilities = model.abilities();
            let shot = self
                .phone
                .picture(abilities.longest_side(screen.size))
                .await
                .map_err(|error| lost(&error))?;
            now.push('\n');
            now.push_str(&prompt::picture(abilities, shot.size));
            picture = Some(shot);
        }
        now.push('\n');
        now.push_str(&prompt::screen(&app, &view.text));
        now.push_str(&prompt::reminder(&self.job.instructions, self.history.last()));
        parts.extend(picture.clone().map(Part::Picture));
        parts.push(Part::Text(now));
        let sees =
            |model: &Option<Arc<dyn Model>>| model.as_ref().is_some_and(|model| model.abilities().sees);
        let eyes = [&self.models.decide, &self.models.see, &self.models.think].into_iter().any(sees);
        let possible = Possible { picture: seeing, eyes, journal: self.job.memory.is_some() };
        let question = Question {
            instructions: prompt::INSTRUCTIONS.to_owned(),
            messages: vec![Message { speaker: Speaker::User, parts }],
            schema: wishes::schema(possible),
            longest_answer: LONGEST_ANSWER,
        };
        Ok((question, picture))
    }

    /// Whether to believe that the goal is reached. A model is asked to think again, once for each reason, if it has done
    /// nothing yet, or if what it has written is still waiting to be sent.
    pub fn accept_done(&mut self, say: &str, screen: &Screen) -> Option<Asked> {
        const IDLE: &str = "You said that it was done, but nothing has been done yet. If the screen shows that the task is \
                            really done, say so again. Otherwise begin";
        const UNSENT: &str = "You said that it was done, but what you have written is still in its field, so it has not been \
                              sent or saved. If it was to be, touch the button for that now. If not, say \"done\" again";
        let mut doubts = [(self.steps.is_empty(), IDLE), (self.is_unsent(screen), UNSENT)].into_iter();
        let told = |doubt: &str| self.history.iter().any(|line| line.contains(doubt));
        if let Some((_, doubt)) = doubts.find(|(applies, doubt)| *applies && !told(doubt)) {
            self.note(doubt);
            return None;
        }
        Some(Asked::Done(sentence(say, "Done.")))
    }

    /// The last thing that was written in this run can still be read in a field.
    fn is_unsent(&self, screen: &Screen) -> bool {
        let written = self.trace.iter().rev().find_map(|deed| match &deed.what {
            RouteDeed::Write { text, .. } => Some(text.trim()),
            _ => None,
        });
        written.is_some_and(|written| {
            !written.is_empty()
                && screen.nodes.iter().any(|node| node.editable && node.text.trim() == written)
        })
    }

    /// Writes a line into what the model is told about the past.
    pub fn note(&mut self, line: &str) {
        self.history.push(format!("{}. {line}", self.history.len() + 1));
    }

    pub async fn search(&mut self, words: &str) {
        let found = self.company.search(words).await;
        let words = quoted(words);
        if found.is_empty() {
            self.note(&format!("Searched the journal for {words}: nothing"));
            return;
        }
        let entries: Vec<String> = found
            .iter()
            .take(3)
            .map(|entry| {
                format!("{}: {}", entry.at.strftime("%Y-%m-%d"), crate::view::data(&entry.text, 400))
            })
            .collect();
        self.note(&format!("Searched the journal for {words}: <journal>{}</journal>", entries.join(" | ")));
    }
}

/// What a model has said to the owner, as one or two sentences.
pub fn sentence(said: &str, otherwise: &str) -> String {
    let said = plain(said, 300);
    if said.is_empty() {
        return otherwise.to_owned();
    }
    if said.ends_with(['.', '!', '?', '…', '。']) { said } else { format!("{said}.") }
}
