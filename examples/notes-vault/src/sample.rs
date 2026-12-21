//! The sample notes a new vault starts with.

/// `(path in the vault, text)`. `{today}` is today's date.
pub const NOTES: &[(&str, &str)] = &[
    (
        "Welcome.md",
        "# Welcome to Notes Vault\n\nYour notes are plain **Markdown files** in a folder. Open them in any editor, sync the folder with any service, keep them for as long as you like.\n\n## Getting around\n- **Search** finds words anywhere in your notes, as you type.\n- Link notes with double brackets: [[Markdown cheatsheet]]. Links to notes that don't exist yet show under *Not written yet*: one click writes them.\n- Every note shows the notes that link to it at the bottom.\n- Write `#tags` anywhere; the **Tags** page lists them.\n- **Split** shows the text and how it reads side by side.\n\n## Try it\n- [ ] Tick this box in the reading view\n- [ ] Open [[Projects/Website relaunch|the launch plan]]\n- [ ] Write today's note with the calendar button\n\n> Edit a note in another app: it changes here a moment later.\n\n#start\n",
    ),
    (
        "Markdown cheatsheet.md",
        "# Markdown cheatsheet\n\n## Text\nMake text **bold**, *italic*, ~~struck out~~ or `code`. Links: [PeroxIDE](https://github.com/deveshrai/perox-tools).\n\n## Lists\n- A point\n  - A point inside it\n1. First\n2. Second\n\n## Tasks\n- [x] Done\n- [ ] To do\n\n## Quotes and code\n> A quote, on a line of its own.\n\n```\nfn main() {\n    println!(\"Hello\");\n}\n```\n\n---\n\nSee also [[Welcome]]. #reference\n",
    ),
    (
        "Projects/Website relaunch.md",
        "# Website relaunch\n\nWe launch on **January 12**. The plan came out of the [[Meeting notes]]; the checklist is in [[Launch checklist]].\n\n## To do\n- [ ] Pricing page copy\n- [x] Cookie banner\n- [ ] Newsletter sign-up in the footer\n- [ ] Accessibility review\n\n## Decisions\n1. Annual plans get two months free.\n2. The blog moves to /journal.\n\n> Ship small, ship often.\n\n#work #launch\n",
    ),
    (
        "Projects/Meeting notes.md",
        "# Meeting notes\n\n## Monday standup\n- Pricing: three tiers, annual toggle\n- Launch date: **Jan 12** (see [[Website relaunch]])\n- Hiring: one more designer in Q1\n\n## Follow-ups\n- [ ] Lee: draft the pricing copy\n- [x] Dana: book the launch party\n\n#work #meetings\n",
    ),
    (
        "Reading list.md",
        "# Reading list\n\n- [x] *The Design of Everyday Things*, Don Norman\n- [ ] *Deep Work*, Cal Newport\n- [ ] *A Philosophy of Software Design*, John Ousterhout\n- [ ] *Working in Public*, Nadia Eghbal\n\nNotes on each go in their own note, linked from here. #books\n",
    ),
    (
        "Ideas.md",
        "# Ideas\n\n- A tiny app that tracks how long the kettle takes #ideas\n- Notes that link to themselves: what would that mean?\n- A weekly review template, in [[Daily/{today}|today's note]]\n\n#ideas\n",
    ),
    (
        "Recipes/Weeknight pasta.md",
        "# Weeknight pasta\n\nServes 2, 20 minutes.\n\n## You need\n- 200 g spaghetti\n- 2 cloves garlic\n- A tin of tomatoes\n- Parmesan, basil\n\n## Method\n1. Boil the pasta in salted water.\n2. Soften the garlic in olive oil; add the tomatoes; simmer 10 minutes.\n3. Toss with the pasta, a splash of its water, cheese and basil.\n\n#recipes #quick\n",
    ),
    (
        "Recipes/Pancakes.md",
        "# Pancakes\n\n1. 150 g flour, 2 eggs, 300 ml milk, a pinch of salt.\n2. Rest 20 minutes.\n3. Thin, in a hot buttered pan.\n\n#recipes\n",
    ),
    (
        "Daily/{today}.md",
        "# {title}\n\n## Today\n- [ ] Review the [[Website relaunch]] to-dos\n- [ ] Read a chapter of *Deep Work*\n\n## Notes\nStarted using Notes Vault. #daily\n",
    ),
];

/// Today's note: its path and first text.
pub fn daily(date: chrono::NaiveDate) -> (String, String) {
    (
        format!("Daily/{}.md", date.format("%Y-%m-%d")),
        format!(
            "# {}\n\n## Today\n- [ ] \n\n## Notes\n\n#daily\n",
            date.format("%A, %B %-d")
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_samples_link_to_each_other() {
        let names: Vec<&str> = NOTES
            .iter()
            .map(|(p, _)| p.rsplit('/').next().unwrap().trim_end_matches(".md"))
            .collect();
        for (_, text) in NOTES {
            for l in crate::md::links(text) {
                let target = l.rsplit('/').next().unwrap();
                let known = names.contains(&target)
                    || target.contains("{today}")
                    || target == "Launch checklist";
                assert!(known, "{l}");
            }
        }
        let (p, t) = daily(chrono::NaiveDate::from_ymd_opt(2026, 12, 8).unwrap());
        assert_eq!(p, "Daily/2026-12-08.md");
        assert!(t.starts_with("# Tuesday, December 8"));
    }
}
