use app::actions::orders;
use app::models::Order;
use app::seeders;
use app::support::lang::{Locale, Text, trans};
use laravel::testing::prelude::*;

#[laravel::test]
async fn pages_share_the_visitors_language_and_its_phrases(app: Application) {
    app.get("/")
        .await
        .assert_inertia()
        .equals("locale", "pt_BR")
        .has("translations");
}

#[laravel::test]
async fn a_visitor_can_switch_to_english_for_their_session(app: Application) {
    let switched = app.put("/locale").json(json!({ "locale": "en" })).await;
    switched.assert_redirect();

    app.get("/")
        .with_cookies_from(&switched)
        .await
        .assert_inertia()
        .equals("locale", "en");
}

#[laravel::test]
async fn refusals_are_worded_in_the_visitors_language(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    let id = orders::random("WH-A").await?;
    let code = Order::find_or_fail(id as u64).await?.code;
    let release = format!("/waretrack/orders/{code}/release");

    app.post(&release)
        .await
        .assert_invalid_messages(&[("order", "não está aguardando liberação")]);

    let switched = app.put("/locale").json(json!({ "locale": "en" })).await;
    app.post(&release)
        .with_cookies_from(&switched)
        .await
        .assert_invalid_messages(&[("order", "is not awaiting release")]);

    Ok(())
}

#[laravel::test]
async fn only_known_languages_are_accepted(app: Application) {
    app.put("/locale")
        .json(json!({ "locale": "fr" }))
        .await
        .assert_unprocessable();
}

#[test]
fn every_phrase_exists_in_both_languages_with_the_same_placeholders() {
    let placeholders = |text: &str| {
        let mut names: Vec<String> = text
            .split(':')
            .skip(1)
            .map(|rest| {
                rest.chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect()
            })
            .filter(|name: &String| !name.is_empty())
            .collect();
        names.sort();
        names
    };

    for (key, portuguese) in Locale::PtBr.lines() {
        let english = Locale::En
            .lines()
            .get(key)
            .unwrap_or_else(|| panic!("`{key}` has no English text"));
        assert_eq!(
            placeholders(portuguese),
            placeholders(english),
            "placeholders differ in `{key}`"
        );
    }
    for key in Locale::En.lines().keys() {
        assert!(Locale::PtBr.lines().contains_key(key), "`{key}` has no Portuguese text");
    }
}

#[test]
fn stored_texts_render_in_each_language_with_nested_phrases() {
    let label = Text::key("stop.truck_loading")
        .with("cargo", Text::key("cargo.beverages"))
        .with("dock", "02");

    assert_eq!(label.render(Locale::PtBr), "Carregando bebidas na Doca 02");
    assert_eq!(label.render(Locale::En), "Loading beverages at dock 02");
    assert_eq!(trans(Locale::En, "missing.key", &[]), "missing.key");
}
