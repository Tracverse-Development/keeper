//! The built-in mind's rules, by what people say.

use super::*;

fn ctx(said: &str, facts: Vec<Fact>) -> Context {
    Context { said: said.into(), assistant_name: "Keeper".into(), identity: String::new(), facts, recent: vec![], elsewhere: vec![], now_local: "Tuesday 25 November 2026, 10:42".into(), may_act: false, visual: true, guard: None, can_act: false, job: String::new(), feelings: None, style: String::new(), attached: None, page: None }
}

#[test]
fn learns_a_name_in_the_second_person() {
    let t = think(&ctx("My name is Ada", vec![]));
    assert_eq!(t.remember[0], Learned { text: "Your name is Ada".into(), category: "identity".into(), about: vec![] });
}

#[test]
fn learns_preferences_and_answers_from_them() {
    let t = think(&ctx("I love sorrel at Christmas", vec![]));
    assert_eq!(t.remember[0].text, "You love sorrel at Christmas");
    assert_eq!(t.remember[0].category, "preference");
    let fact = Fact::new("Your favourite drink is sorrel", "preference", "2026-11-25T10:00:00Z");
    let a = think(&ctx("what's my favourite drink?", vec![fact]));
    assert!(a.reply.contains("sorrel"), "{}", a.reply);
}

// FIX-0069: two statements joined by "and" are two facts.
#[test]
fn two_statements_are_two_facts() {
    let t = think(&ctx("I love gardening and my dog is called Biscuit", vec![]));
    let texts: Vec<&str> = t.remember.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(texts, ["You love gardening", "Your dog is called Biscuit"]);
    assert_eq!((t.remember[0].category.as_str(), t.remember[1].category.as_str()), ("preference", "person"));
    assert_eq!(t.reply, "Got it. I'll remember that you love gardening, and that your dog is called Biscuit.");
    let one = think(&ctx("I love fish and chips", vec![]));
    assert_eq!(one.remember.len(), 1, "\"and\" inside one statement stays one fact");
    let correction = think(&ctx("actually my favourite colour is blue", vec![]));
    assert_eq!(correction.remember[0].text, "Your favourite colour is blue");
}

#[test]
fn memory_questions_and_forgetting_become_requests() {
    let q = think(&ctx("what did you do today?", vec![]));
    assert_eq!((q.actions[0].skill.as_str(), q.actions[0].input["question"].as_str(), q.actions[0].input["days"].as_str()), ("ask-memory", Some("actions-recent"), Some("1")));
    assert_eq!(think(&ctx("what did we talk about this week", vec![])).actions[0].input["question"], "turns-recent");
    let f = think(&ctx("forget that I live in Port of Spain", vec![]));
    assert_eq!(f.forget, vec!["You live in Port of Spain".to_string()]);
}

// FIX-0053: "My name is Amos and I love cricket" saved the name as "Amos and I love cricket".
#[test]
fn a_name_stops_at_a_joining_word_and_the_rest_is_learned_too() {
    let t = think(&ctx("My name is Amos and I love cricket", vec![]));
    let learned: Vec<(&str, &str)> = t.remember.iter().map(|l| (l.text.as_str(), l.category.as_str())).collect();
    assert_eq!(learned, vec![("Your name is Amos", "identity"), ("You love cricket", "preference")]);
    assert!(t.reply.contains("Amos") && t.reply.contains("you love cricket"), "{}", t.reply);
    for (said, name) in [("Hi, my name is Mary Jane.", "Mary Jane"), ("my name is Ada, I live in Port of Spain", "Ada"), ("call me Ishmael!", "Ishmael"), ("My name's Kwame but everyone calls me K", "Kwame")] {
        assert_eq!(think(&ctx(said, vec![])).remember[0].text, format!("Your name is {name}"), "{said}");
    }
    let place = think(&ctx("my name is Ada, I live in Port of Spain", vec![]));
    assert_eq!(place.remember[1].text, "You live in Port of Spain");
    assert_eq!(think(&ctx("My name is Kwame but everyone calls me K", vec![])).remember.len(), 1, "not a statement: only the name");
}

// FIX-0068: "Hi Nova! My name is Sam and I love gardening." learned nothing.
#[test]
fn a_greeting_with_the_keepers_name_does_not_hide_what_follows() {
    let mut c = ctx("Hi Nova! My name is Sam and I love gardening.", vec![]);
    c.assistant_name = "Nova".into();
    let learned: Vec<String> = think(&c).remember.into_iter().map(|l| l.text).collect();
    assert_eq!(learned, vec!["Your name is Sam".to_string(), "You love gardening".to_string()]);
    c.said = "Hi Nova".into();
    assert!(think(&c).reply.starts_with("Hello, I'm Nova"), "a greeting alone is greeted");
}

// FIX-0068: "thanks!", "who are you?" and "where do I live?" (nothing known) were answered
// with the list of what the built-in mind can do.
#[test]
fn everyday_words_get_a_plain_answer() {
    let mut c = ctx("thanks!", vec![]);
    c.assistant_name = "Nova".into();
    assert_eq!(think(&c).reply, "You're welcome.");
    c.said = "Thank you so much Nova".into();
    assert_eq!(think(&c).reply, "You're welcome.");
    c.said = "who are you?".into();
    assert!(think(&c).reply.starts_with("I'm Nova, your keeper."));
    c.said = "where do I live?".into();
    assert_eq!(think(&c).reply, "I don't know that yet. Tell me, and I'll remember it.");
    c.said = "what's my IP address?".into();
    assert!(think(&c).reply.starts_with("I'm using my built-in mind"), "a question about the computer is not a missing fact");
    c.said = "thanks for nothing, that was wrong".into();
    assert_ne!(think(&c).reply, "You're welcome.");
}

// FIX-0053: the built-in mind held its own copies of abilities (remind, open, switch engine,
// list reminders) that misread "show me a video…" as an app and "remind me in 10 minutes
// to…" as nothing. Those are abilities now, run by their own words before any mind.
#[test]
fn the_built_in_mind_holds_no_ability_rules() {
    let names: Vec<&str> = RULES.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["memory_question", "forget", "my_name_is", "remember_that", "statement", "recall_all", "recall_actions", "ask_name", "who_are_you", "thanks", "time_now", "greeting", "help", "question_about_me"]);
    let system = crate::keepers::kit::roles::get("system");
    for said in ["remind me to call Maya in 10 minutes", "remind me in 10 minutes to stretch", "open Notes", "open umojaark.com", "switch your brain to Claude Code", "What reminders do I have?", "show me a video on how to tie a tie", "turn on dark mode"] {
        assert!(think(&ctx(said, vec![])).actions.is_empty(), "{said} is not the built-in mind's");
        assert!(crate::sdk::instant::asked(said, &system).is_some(), "{said} is an ability's own words");
    }
}

#[test]
fn the_time_here_is_not_the_time_elsewhere() {
    assert_eq!(think(&ctx("what time is it?", vec![])).reply, "It's Tuesday 25 November 2026, 10:42.");
    assert!(!think(&ctx("what time is it in Atlantis?", vec![])).reply.contains("10:42"));
}

#[test]
fn help_says_what_works_without_an_ai() {
    let said = think(&ctx("what can you do?", vec![])).reply;
    assert!(said.contains("without an AI") && said.contains("remind me in 10 minutes") && said.contains("video"), "{said}");
    assert!(think(&ctx("remind me to call Maya at 5", vec![])).reply.contains("5 pm"), "an unclear time is asked about");
}

#[test]
fn pronouns_swap_cleanly() {
    assert_eq!(to_second_person("I'm allergic to my cat, I think"), "You're allergic to your cat, you think");
}
