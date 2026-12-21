"""Notes Vault: the main window, made in the designer."""
from builder import Form, W, q, Rust

INK = "#1c1917"
MUTED = "#78716c"
LINE = "#e7e5e4"
ACCENT = "#d97706"
SOFT = "#fef3c7"
BG = "#fbfaf7"
C = "root.compact"


def button(id, text, on, primary=False, icon=None, danger=False, **props):
    p = dict(text=text, **props)
    if primary:
        p["primary"] = "true"
    if danger:
        p["danger"] = "true"
    if icon:
        p["icon"] = icon
    return W("ActionButton", id, on={"clicked": on}, **p)


def panel(id, *children, **props):
    p = dict(background="#ffffff", border_radius="14px", border_width="1px", border_color=LINE)
    p.update(props)
    return W("Rectangle", id, **p)[W("VerticalLayout", padding="18px", spacing="12px", alignment="start")[children]]


def heading(text):
    return W("Text", text=q(text), font_size="15px", font_weight="700", color=INK)


SAMPLE_BLOCKS = ('[{ kind: 1, text: @markdown("Website relaunch") }, { kind: 0, text: @markdown("We launch on **January 12**. '
                 'See [Meeting notes](note:Meeting%20notes) for the plan and [the brief](https://example.com).") }, '
                 '{ kind: 2, text: @markdown("To do") }, { kind: 5, text: @markdown("Pricing page copy"), line: 5 }, '
                 '{ kind: 5, text: @markdown("~~Cookie banner~~"), done: true, line: 6 }, '
                 '{ kind: 4, text: @markdown("Check the numbers with *finance*"), mark: "•" }, '
                 '{ kind: 7, text: @markdown("Ship small, ship often.") }, { kind: 6, code: "npm run build\\nnpm run deploy" }]')


def build_main(ide, path):
    ui = Form(ide, path)
    ui.clear(props=())
    icons = {n: ui.icon(n) for n in [
        "notebook-pen", "hash", "settings", "plus", "search", "calendar-days", "trash-2", "folder-open",
        "pencil", "eye", "columns-2", "arrow-left", "link", "file-plus", "refresh-cw", "sparkles",
        "triangle-alert", "x", "check", "folder"]}
    I = lambda n: icons[n]

    props = [
        ("compact", "bool", "self.width < 860px", "out"),
        ("page", "int", "0", "in-out"),
        ("toast", "string", q(""), "in-out"),
        ("vault_name", "string", q("Vault"), "in"),
        # The list
        ("search", "string", q(""), "in-out"),
        ("folders", "[string]", '["All notes", "Daily", "Projects", "Recipes"]', "in"),
        ("folder", "int", "0", "in-out"),
        ("sort", "int", "0", "in-out"),
        ("notes", "[NoteItem]", '[{ id: 1, title: "Website relaunch", detail: @markdown("We launch on **January 12**."), meta: "Projects · today · #work", selected: true }, { id: 2, title: "Meeting notes", detail: @markdown("Agenda: pricing, launch date, hiring."), meta: "yesterday · #work #meetings" }, { id: 3, title: "Reading list", detail: @markdown("*The Design of Everyday Things*, *Deep Work*"), meta: "Dec 2 · #books" }]', "in"),
        ("list_note", "string", q("12 notes"), "in"),
        # The note
        ("has_note", "bool", "true", "in"),
        ("note_open", "bool", "false", "in-out"),
        ("note_name", "string", q("Website relaunch"), "in-out"),
        ("note_text", "string", q("# Website relaunch\n\nWe launch on **January 12**. See [Meeting notes](note:Meeting%20notes) for the plan.\n\n## To do\n- [ ] Pricing page copy\n- [x] Cookie banner\n"), "in-out"),
        ("note_where", "string", q("Projects/Website relaunch.md"), "in"),
        ("note_status", "string", q("Saved · 214 words"), "in"),
        ("dirty", "bool", "false", "in-out"),
        ("mode", "int", "2", "in-out"),
        ("blocks", "[Block]", SAMPLE_BLOCKS, "in"),
        ("backlinks", "[NoteItem]", '[{ id: 2, title: "Meeting notes", detail: @markdown("…the plan for the **Website relaunch** is…"), meta: "yesterday" }]', "in"),
        ("missing", "[string]", '["Launch checklist"]', "in"),
        ("conflict", "bool", "false", "in"),
        ("font_size", "int", "15", "in-out"),
        # Tags
        ("tags", "[string]", '["#work  12", "#books  4", "#meetings  6", "#recipes  5", "#ideas  3"]', "in"),
        # Settings
        ("vault_dir", "string", q("~/Documents/Notes"), "in"),
        ("vault_note", "string", q("38 notes · 6 folders · searched as you type"), "in"),
        ("trash_note", "string", q("2 notes in the trash"), "in"),
        ("delete_armed", "bool", "false", "in-out"),
    ]
    for name, ty, default, vis in props:
        ui.prop(name, ty, default, vis)

    for name, params in [
        ("page_changed", [("index", "int")]), ("search_changed", []), ("folder_changed", []),
        ("sort_changed", [("index", "int")]), ("note_clicked", [("id", "int")]),
        ("new_note", []), ("daily_note", []), ("delete_note", []), ("rename_note", []),
        ("text_edited", []), ("autosave", []), ("mode_changed", [("index", "int")]),
        ("open_link", [("target", "string")]), ("toggle_task", [("line", "int")]),
        ("create_missing", [("name", "string")]), ("keep_mine", []), ("use_theirs", []),
        ("tag_clicked", [("tag", "string")]), ("reveal_note", []),
        ("choose_vault", []), ("default_vault", []), ("open_vault", []), ("reindex", []),
        ("load_sample", []), ("empty_trash", []), ("font_changed", []), ("poll", []),
    ]:
        ui.callback(name, params)

    ui.root(title=q("Notes Vault"), preferred_width="1280px", preferred_height="820px", min_width="360px",
            min_height="560px", background=BG, icon='@image-url("images/app-icon.svg")')

    ui.add("#", W("Timer", "poller", interval="2s", running="true", on={"triggered": Rust("poll")}))
    ui.add("#", W("Timer", "saver", interval="700ms", running="root.dirty", on={"triggered": Rust("autosave")}))
    ui.add("#", W("Timer", "toast_timer", interval="3s", running='root.toast != ""',
                  on={"triggered": 'root.toast = "";'}))

    ui.add("#", W("AdaptiveNav"))
    ui.x("designer.remove_widget", widget="home")
    ui.x("designer.remove_widget", widget="settings")
    for k, v in dict(
        title=q("Notes Vault"), subtitle="root.vault_name", logo='@image-url("images/app-icon.svg")',
        pages='["Notes", "Tags", "Settings"]',
        icons=f'[{I("notebook-pen")}, {I("hash")}, {I("settings")}]',
        current="<=> root.page", sidebar_background="#f5f3ee", sidebar_foreground="#44403c",
        selected_background=SOFT, selected_foreground="#92400e", accent=ACCENT, sidebar_width="210px",
    ).items():
        ui.set("nav", k, v)
    ui.handler("nav", "page-changed(index)", Rust("page_changed"))

    # Notes: the list beside the note (one at a time on a phone).
    note_list = W("VerticalLayout", "list_col", header=f"if !{C} || !root.note_open", spacing="10px",
                  width=f"{C} ? parent.width : 320px", padding=f"{C} ? 14px : 18px",
                  padding_right=f"{C} ? 14px : 10px")[
        W("HorizontalLayout", spacing="8px")[
            W("LineEdit", "search_edit", text="<=> root.search", placeholder_text=q("Search notes"),
              horizontal_stretch="1", on={"edited(text)": Rust("search_changed")}),
            button("new_btn", q(""), Rust("new_note"), primary=True, icon=I("plus")),
            button("daily_btn", q(""), Rust("daily_note"), icon=I("calendar-days")),
        ],
        W("HorizontalLayout", spacing="8px")[
            W("ComboBox", "folder_box", model="root.folders", current_index="<=> root.folder",
              horizontal_stretch="1", on={"selected(value)": Rust("folder_changed")}),
            W("Chip", header='for s[i] in ["Recent", "A–Z"]', text="s", selected="root.sort == i",
              y="(parent.height - self.height) / 2", on={"clicked": "root.sort = i; root.sort-changed(i);"}),
        ],
        W("Text", text="root.list_note", font_size="12px", color=MUTED),
        W("ScrollView", "list_scroll", vertical_stretch="1")[
            W("VerticalLayout", width="list_scroll.visible-width", alignment="start")[
                W("NoteRow", header="for n in root.notes", note="n", on={"clicked(id)": Rust("note_clicked")}),
            ],
        ],
    ]

    def mode_chip(i, text):
        return W("Chip", text=q(text), selected=f"root.mode == {i}", y="(parent.height - self.height) / 2",
                 on={"clicked": f"root.mode = {i}; root.mode-changed({i});"})

    preview = W("ScrollView", "preview_scroll", header="if root.mode != 0", horizontal_stretch="1")[
        W("VerticalLayout", width="preview_scroll.visible-width", padding=f"{C} ? 16px : 28px",
          padding_top="12px", alignment="start")[
            W("MdBlock", header="for b in root.blocks", block="b", size="root.font-size * 1px",
              on={"link(target)": Rust("open_link"), "toggle(line)": Rust("toggle_task")}),
            W("VerticalLayout", header="if root.backlinks.length > 0 || root.missing.length > 0",
              padding_top="28px", spacing="8px")[
                W("Rectangle", height="1px", background=LINE),
                W("Text", header="if root.backlinks.length > 0", text=q("LINKED FROM"), font_size="11px",
                  font_weight="700", color=MUTED),
                W("NoteRow", header="for n in root.backlinks", note="n", on={"clicked(id)": Rust("note_clicked")}),
                W("Text", header="if root.missing.length > 0", text=q("NOT WRITTEN YET"), font_size="11px",
                  font_weight="700", color=MUTED),
                W("FlexboxLayout", header="if root.missing.length > 0", spacing="6px")[
                    W("Chip", header="for m in root.missing", text='"+ " + m',
                      on={"clicked": "root.create-missing(m);"}),
                ],
            ],
        ],
    ]
    editor = W("TextEdit", "editor", header=f"if root.mode == 0 || (root.mode == 1 && !{C})", text="<=> root.note_text",
               font_size="root.font-size * 1px", wrap="word-wrap", horizontal_stretch="1",
               on={"edited(text)": "root.dirty = true;"})

    note_view = W("VerticalLayout", "note_col", header=f"if !{C} || root.note_open", horizontal_stretch="1",
                  padding=f"{C} ? 10px : 18px", padding_left=f"{C} ? 10px : 8px", spacing="10px")[
        W("HorizontalLayout", "note_bar", header="if root.has_note", spacing="8px")[
            button("back_btn", q(""), "root.note_open = false;", icon=I("arrow-left"), header=f"if {C}"),
            W("LineEdit", "name_edit", text="<=> root.note_name", horizontal_stretch="1",
              on={"accepted(text)": Rust("rename_note")}),
            W("HorizontalLayout", spacing="4px")[
                mode_chip(0, "Edit"),
                W("Chip", header=f"if !{C}", text=q("Split"), selected="root.mode == 1",
                  y="(parent.height - self.height) / 2", on={"clicked": "root.mode = 1; root.mode-changed(1);"}),
                mode_chip(2, "Read"),
            ],
            button("reveal_btn", q(""), Rust("reveal_note"), icon=I("folder-open"), header=f"if !{C}"),
            button("delete_btn", q(""), Rust("delete_note"), icon=I("trash-2"), danger=True),
        ],
        W("Rectangle", "conflict_bar", header="if root.conflict && root.has_note", background="#fff7ed",
          border_radius="10px", border_width="1px", border_color="#fed7aa")[
            W("HorizontalLayout", padding="10px", spacing="10px")[
                W("Image", source=I("triangle-alert"), colorize="#c2410c", width="18px", height="18px",
                  y="(parent.height - self.height) / 2"),
                W("Text", text=q("This note changed on disk while you were editing it."), font_size="13px",
                  color="#9a3412", wrap="word-wrap", vertical_alignment="center", horizontal_stretch="1"),
                button("keep_btn", q("Keep mine"), Rust("keep_mine")),
                button("theirs_btn", q("Use theirs"), Rust("use_theirs")),
            ],
        ],
        W("Rectangle", "paper", header="if root.has_note", background="#ffffff", border_radius="14px",
          border_width="1px", border_color=LINE, vertical_stretch="1")[
            W("HorizontalLayout", padding="2px", spacing="0px")[
                editor,
                W("Rectangle", header=f"if root.mode == 1 && !{C}", width="1px", background=LINE),
                preview,
            ],
        ],
        W("Text", header="if root.has_note", text='root.note_where + "  ·  " + root.note_status',
          font_size="11px", color="#a8a29e", overflow="elide"),
        W("VerticalLayout", header="if !root.has_note", alignment="center", spacing="12px", vertical_stretch="1")[
            W("Text", text=q("No note open. Pick one, or start a new one."), font_size="14px", color=MUTED,
              horizontal_alignment="center"),
            W("HorizontalLayout", alignment="center", spacing="8px")[
                button("empty_new", q("New note"), Rust("new_note"), primary=True, icon=I("plus")),
                button("empty_daily", q("Today's note"), Rust("daily_note"), icon=I("calendar-days")),
            ],
        ],
    ]
    notes_page = W("HorizontalLayout", "notes_page", header="if nav.current == 0", spacing="0px")[
        note_list,
        W("Rectangle", header=f"if !{C}", width="1px", background=LINE),
        note_view,
    ]

    tags_page = W("ScrollView", "tags_scroll", header="if nav.current == 1")[
        W("VerticalLayout", width="tags_scroll.visible-width", padding=f"{C} ? 14px : 28px", spacing="16px",
          alignment="start")[
            W("Text", text=q("Tags"), font_size=f"{C} ? 22px : 26px", font_weight="700", color=INK),
            W("Text", text=q("Every #tag in your notes. Pick one to see its notes."), font_size="13px", color=MUTED),
            W("FlexboxLayout", "tag_cloud", spacing="8px")[
                W("Chip", header="for t in root.tags", text="t", on={"clicked": "root.tag-clicked(t);"}),
            ],
            W("Text", header="if root.tags.length == 0", text=q("No tags yet: write #something in a note."),
              font_size="13px", color=MUTED),
        ],
    ]

    settings_page = W("ScrollView", "set_scroll", header="if nav.current == 2")[
        W("VerticalLayout", width="set_scroll.visible-width", padding=f"{C} ? 14px : 28px", spacing="16px",
          alignment="start")[
            W("Text", text=q("Settings"), font_size=f"{C} ? 22px : 26px", font_weight="700", color=INK),
            panel("vault_card",
                  heading("Your vault"),
                  W("Text", text=q("Your notes are plain Markdown files in a folder: open them in any editor, sync them with any service, keep them forever. Changes made elsewhere show up here in a couple of seconds."),
                    font_size="13px", color=MUTED, wrap="word-wrap"),
                  W("Rectangle", background="#fafaf9", border_radius="10px", border_width="1px", border_color=LINE)[
                      W("HorizontalLayout", padding="12px", spacing="10px")[
                          W("Image", source=I("folder"), colorize=ACCENT, width="20px", height="20px",
                            y="(parent.height - self.height) / 2"),
                          W("VerticalLayout", spacing="2px", horizontal_stretch="1")[
                              W("Text", text="root.vault_dir", font_size="13px", font_weight="600", color=INK,
                                overflow="elide"),
                              W("Text", text="root.vault_note", font_size="12px", color=MUTED),
                          ],
                      ],
                  ],
                  W("FlexboxLayout", spacing="8px")[
                      button("choose_vault_btn", q("Choose a folder"), Rust("choose_vault"), icon=I("folder-open")),
                      button("open_vault_btn", q("Show in folder"), Rust("open_vault"), icon=I("folder")),
                      button("default_vault_btn", q("Use the app's folder"), Rust("default_vault")),
                      button("reindex_btn", q("Read again"), Rust("reindex"), icon=I("refresh-cw")),
                  ]),
            panel("reading_card",
                  heading("Reading and writing"),
                  W("HorizontalLayout", spacing="12px")[
                      W("Text", text=q("Text size"), font_size="13px", color=INK, vertical_alignment="center",
                        horizontal_stretch="1"),
                      W("SpinBox", "font_box", minimum="11", maximum="26", value="<=> root.font_size", width="130px",
                        on={"edited(value)": Rust("font_changed")}),
                  ]),
            panel("data_card",
                  heading("Trash and samples"),
                  W("Text", text="root.trash_note", font_size="13px", color=MUTED),
                  W("FlexboxLayout", spacing="8px")[
                      button("sample_btn", q("Add the sample notes"), Rust("load_sample"), icon=I("sparkles")),
                      button("trash_btn", 'root.delete_armed ? "Press again to empty it" : "Empty the trash"',
                             Rust("empty_trash"), danger=True, icon=I("trash-2")),
                  ]),
        ],
    ]

    for p in [notes_page, tags_page, settings_page]:
        ui.add("nav", p)

    ui.add("#", W("Rectangle", "toast_box", header='if root.toast != ""', background=INK, border_radius="10px",
                  width="min(self.preferred-width, parent.width - 32px)", height="44px",
                  x="(parent.width - self.width) / 2",
                  y=f"parent.height - self.height - ({C} ? 80px : 24px) - root.safe-area-insets.bottom")[
        W("HorizontalLayout", padding_left="16px", padding_right="16px")[
            W("Text", text="root.toast", color="#ffffff", font_size="13px", vertical_alignment="center",
              overflow="elide"),
        ],
    ])
    ui.save()
    return ui
