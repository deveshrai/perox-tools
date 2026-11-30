# Translations

An app's text can be translated into other languages. Slint does it the standard way: text written as `@tr("Save")` is looked up in gettext `.po` files, which the build puts inside the app. When the app starts, it uses the system's language if it has it.

## Making text translatable

Select an element and, beside a text property in the inspector, click **translate** to wrap it in `@tr(…)`. Or press **Make all text translatable** in the **Translations…** window to do every plain string on the form at once.

```slint
Button { text: @tr("Save"); }
Text { text: @tr("{} files", root.count); }
```

`{}` marks where a value goes, so translators can move it.

## Adding a language

**Translations…**, on the designer's toolbar, opens the Translations window: every translatable string in the form's folder, one column per language.

1. **Add language**, and pick it (`de`, `fr`, `pt-BR`, …).
2. Type each translation in its column. Empty ones fall back to the original.
3. **Preview in** shows the form in that language, in the designer.

![A form previewed in German](../../screenshots/translated-app.png)

The translations are saved as `ui/translations/<language>/LC_MESSAGES/<app>.po`, which translators' tools (Poedit, Weblate, Crowdin) also read and write.

## In the app

The build bundles every language under `ui/translations/`, and the app picks the system's language at start. To choose one yourself (from a setting, say):

```rust
{{#include ../../../examples/manual-samples/src/models_samples.rs:language}}
```

Text you set from Rust isn't translated by `@tr`. Keep translatable text in `.slint` where you can, or translate it in Rust with your own lookup.

## Context

Each string's context is the component it's in, so the same English word can be translated differently in two windows. Write `@tr("Menu" => "Open")` to give a context yourself.
