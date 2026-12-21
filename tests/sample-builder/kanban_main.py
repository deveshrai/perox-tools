"""Team Kanban: the main window, made in the designer."""
from builder import Form, W, q, Rust
from kanban_parts import SAMPLE_COLUMNS

INK = "#0f172a"
MUTED = "#64748b"
LINE = "#e2e8f0"
ACCENT = "#7c3aed"
BG = "#f7f7fb"
DANGER = "#dc2626"
C = "root.compact"


def page(nav_index, id, title, subtitle, actions=(), body=(), scroll=True, title_expr=None):
    head = W("HorizontalLayout", f"{id}_head", spacing="12px")[
        W("VerticalLayout", alignment="center", spacing="2px", horizontal_stretch="1")[
            W("Text", text=title_expr or q(title), font_size=f"{C} ? 22px : 26px", font_weight="700", color=INK,
              overflow="elide"),
            W("Text", text=subtitle, font_size="13px", color=MUTED, overflow="elide"),
        ],
        W("VerticalLayout", alignment="center")[W("HorizontalLayout", spacing="8px")[list(actions)]] if actions else None,
    ]
    pad = dict(padding=f"{C} ? 14px : 28px", padding_top=f"{C} ? 14px : 26px", spacing=f"{C} ? 12px : 18px")
    if not scroll:
        return W("VerticalLayout", id, header=f"if nav.current == {nav_index}", **pad)[head, *body]
    sv = f"{id}_scroll"
    return W("ScrollView", sv, header=f"if nav.current == {nav_index}")[
        W("VerticalLayout", id, width=f"{sv}.visible-width", min_height=f"{sv}.visible-height", alignment="start",
          **pad)[head, *body]
    ]


def button(id, text, on, primary=False, icon=None, danger=False, **props):
    p = dict(text=text, **props)
    if primary:
        p["primary"] = "true"
    if danger:
        p["danger"] = "true"
    if icon:
        p["icon"] = icon
    return W("ActionButton", id, on={"clicked": on}, **p)


def field(label, child, **props):
    return W("Field", label=q(label), **props)[child]


def line_edit(id, bind, placeholder="", **props):
    return W("LineEdit", id, text=f"<=> root.{bind}", placeholder_text=q(placeholder), **props)


def card(id, title=None, *children, **props):
    p = dict(background="#ffffff", border_radius="14px", border_width="1px", border_color=LINE)
    p.update(props)
    inner = W("VerticalLayout", padding="18px", spacing="12px", alignment="start")[
        W("Text", text=q(title), font_size="15px", font_weight="700", color=INK) if title else None,
        *children,
    ]
    return W("Rectangle", id, **p)[inner]


def build_main(ide, path):
    ui = Form(ide, path)
    ui.clear(props=())
    icons = {n: ui.icon(n) for n in [
        "layout-grid", "kanban", "circle-check-big", "settings", "plus", "search", "folder-sync",
        "refresh-cw", "download", "trash-2", "x", "check", "users", "tag", "calendar", "arrow-left",
        "arrow-right", "pencil", "folder-open", "hard-drive", "sparkles"]}
    I = lambda n: icons[n]

    ui.struct("Toggle", [("id", "int"), ("name", "string"), ("color", "color"), ("on", "bool")])
    props = [
        ("compact", "bool", "self.width < 800px", "out"),
        ("page", "int", "1", "in-out"),
        ("toast", "string", q(""), "in-out"),
        ("user_name", "string", q("Dana Reyes"), "in"),
        ("boards", "[BoardItem]", '[{ id: 1, name: "Website relaunch", color: #7c3aed, detail: "14 cards · 4 columns", updated: "Edited 2 h ago", people: ["DR", "LP", "JW"] }, { id: 2, name: "Mobile app", color: #0ea5e9, detail: "9 cards · 3 columns", updated: "Edited yesterday", people: ["DR"] }]', "in"),
        ("boards_note", "string", q("2 boards, kept in a folder you can sync"), "in"),
        ("has_board", "bool", "true", "in"),
        ("board_name", "string", q("Website relaunch"), "in"),
        ("board_color", "color", ACCENT, "in"),
        ("board_note", "string", q("14 cards · 3 people"), "in"),
        ("board_people", "[string]", '["DR", "LP", "JW"]', "in"),
        ("columns", "[Column]", SAMPLE_COLUMNS, "in"),
        ("board_column", "int", "0", "in-out"),
        ("search", "string", q(""), "in-out"),
        ("filter", "int", "0", "in-out"),
        ("tasks", "[Task]", '[{ header: true, title: "OVERDUE" }, { board: 1, id: 1, title: "Write the release notes", where: "Website relaunch · To do", color: #7c3aed, due: "Dec 6", due_tint: #dc2626 }, { header: true, title: "THIS WEEK" }, { board: 1, id: 2, title: "Checkout API", where: "Website relaunch · Doing", color: #7c3aed, due: "Fri", due_tint: #d97706 }]', "in"),
        ("tasks_note", "string", q("2 cards are yours"), "in"),
        ("s_name", "string", q("Dana Reyes"), "in-out"),
        ("sync_dir", "string", q("~/Library/Application Support/Team Kanban/boards"), "in"),
        ("sync_note", "string", q("On this device only. Choose a synced folder to share boards."), "in"),
        ("syncing", "bool", "false", "in"),
        ("delete_armed", "bool", "false", "in-out"),
        # The card panel.
        ("panel", "bool", "false", "in-out"),
        ("k_existing", "bool", "true", "in"),
        ("k_title", "string", q("Design the onboarding screens"), "in-out"),
        ("k_notes", "string", q("Three screens: welcome, sign in, first board."), "in-out"),
        ("k_column", "int", "0", "in-out"),
        ("k_person", "int", "1", "in-out"),
        ("k_due", "string", q("2026-12-12"), "in-out"),
        ("k_tags", "[Toggle]", '[{ id: 1, name: "Design", color: #ec4899, on: true }, { id: 2, name: "Backend", color: #6366f1 }, { id: 3, name: "Docs", color: #10b981 }]', "in"),
        ("k_checks", "[CheckItem]", '[{ id: 1, text: "Sketch the flows", done: true }, { id: 2, text: "High-fidelity mockups" }]', "in"),
        ("k_progress", "float", "0.5", "in"),
        ("k_check_note", "string", q("1 of 2 done"), "in"),
        ("k_new_item", "string", q(""), "in-out"),
        ("k_meta", "string", q("Added by Dana Reyes on Dec 3 · changed today"), "in"),
        ("column_names", "[string]", '["To do", "Doing", "Done"]', "in"),
        ("people_names", "[string]", '["Nobody", "Dana Reyes", "Lee Park"]', "in"),
        # The sheet: a board's settings, a new board, a column.
        ("sheet", "string", q(""), "in-out"),
        ("sheet_title", "string", q(""), "in"),
        ("sheet_error", "string", q(""), "in-out"),
        ("b_name", "string", q(""), "in-out"),
        ("b_color", "int", "0", "in-out"),
        ("b_template", "int", "0", "in-out"),
        ("templates", "[string]", '["Simple: To do, Doing, Done", "Software: Backlog, In progress, Review, Done", "Content: Ideas, Writing, Editing, Published", "Empty"]', "in"),
        ("colors", "[color]", "[#7c3aed, #0ea5e9, #10b981, #f59e0b, #ec4899, #ef4444, #6366f1, #14b8a6]", "in"),
        ("members", "[Named]", '[{ id: 1, name: "Dana Reyes", color: #0ea5e9 }, { id: 2, name: "Lee Park", color: #f59e0b }]', "in"),
        ("labels", "[Named]", '[{ id: 1, name: "Design", color: #ec4899 }, { id: 2, name: "Backend", color: #6366f1 }]', "in"),
        ("b_new_member", "string", q(""), "in-out"),
        ("b_new_label", "string", q(""), "in-out"),
        ("c_name", "string", q(""), "in-out"),
        ("c_wip", "string", q(""), "in-out"),
    ]
    for name, ty, default, vis in props:
        ui.prop(name, ty, default, vis)

    for name, params in [
        ("page_changed", [("index", "int")]), ("open_board", [("id", "int")]), ("new_board", []),
        ("save_board", []), ("delete_board", []), ("board_settings", []),
        ("card_clicked", [("id", "int")]), ("card_moved", [("id", "int"), ("column", "int"), ("index", "int")]),
        ("add_card", [("column", "int")]), ("save_card", []), ("delete_card", []), ("close_card", []),
        ("toggle_tag", [("id", "int")]), ("toggle_check", [("id", "int")]), ("remove_check", [("id", "int")]),
        ("add_check", []), ("move_card", [("step", "int")]),
        ("column_clicked", [("id", "int")]), ("save_column", []), ("delete_column", []),
        ("shift_column", [("step", "int")]), ("add_column", []),
        ("add_member", []), ("remove_member", [("id", "int")]), ("add_label", []), ("remove_label", [("id", "int")]),
        ("search_changed", []), ("filter_changed", [("index", "int")]),
        ("task_clicked", [("board", "int"), ("id", "int")]),
        ("date_picked", [("year", "int"), ("month", "int"), ("day", "int")]), ("clear_due", []),
        ("save_settings", []), ("choose_sync", []), ("use_local", []), ("sync_now", []),
        ("export_markdown", []), ("load_sample", []), ("delete_all", []), ("poll", []),
    ]:
        ui.callback(name, params)

    ui.root(title=q("Team Kanban"), preferred_width="1280px", preferred_height="820px", min_width="360px",
            min_height="560px", background=BG, icon='@image-url("images/app-icon.svg")')

    ui.add("#", W("Timer", "poller", interval="3s", running="true", on={"triggered": Rust("poll")}))
    ui.add("#", W("Timer", "toast_timer", interval="3s", running='root.toast != ""',
                  on={"triggered": 'root.toast = "";'}))
    ui.add("#", W("DatePickerPopup", "picker", title=q("Due date"), x="(parent.width - 360px) / 2", y="80px",
                  on={"accepted(date)": "root.date_picked(date.year, date.month, date.day); picker.close();",
                      "canceled": "picker.close();"}))

    ui.add("#", W("AdaptiveNav"))
    ui.x("designer.remove_widget", widget="home")
    ui.x("designer.remove_widget", widget="settings")
    for k, v in dict(
        title=q("Team Kanban"), subtitle="root.user_name", logo='@image-url("images/app-icon.svg")',
        pages='["Boards", "Board", "My work", "Settings"]',
        icons=f'[{I("layout-grid")}, {I("kanban")}, {I("circle-check-big")}, {I("settings")}]',
        current="<=> root.page", sidebar_background="#ffffff", sidebar_foreground="#334155",
        selected_background="#ede9fe", selected_foreground="#5b21b6", accent=ACCENT, sidebar_width="224px",
    ).items():
        ui.set("nav", k, v)
    ui.handler("nav", "page-changed(index)", Rust("page_changed"))

    boards_page = page(0, "boards_page", "Boards", "root.boards_note", actions=[
        button("new_board_btn", q("New board"), Rust("new_board"), primary=True, icon=I("plus")),
    ], body=[
        W("FlexboxLayout", "tiles", spacing="16px")[
            W("BoardTile", header="for b in root.boards", board="b", on={"clicked(id)": Rust("open_board")}),
        ],
        W("Text", header="if root.boards.length == 0",
          text=q("No boards yet. Make one, or load the sample boards in Settings."), font_size="13px", color=MUTED),
    ])

    board_page = page(1, "board_page", "", "root.board_note", scroll=False, title_expr="root.board_name", actions=[
        W("HorizontalLayout", header=f"if !{C}", spacing="-6px", alignment="end")[
            W("Avatar", header="for p in root.board_people", initials="p", tint="root.board_color", size="30px"),
        ],
        button("board_settings_btn", q(""), Rust("board_settings"), icon=I("settings"), header="if root.has_board"),
        button("add_column_btn", q("Column"), Rust("add_column"), icon=I("plus"), header=f"if root.has_board && !{C}"),
    ], body=[
        W("HorizontalLayout", "board_tools", header="if root.has_board", spacing="8px")[
            W("LineEdit", "search_edit", text="<=> root.search", placeholder_text=q("Search cards"),
              horizontal_stretch="1", max_width=f"{C} ? 100000px : 320px",
              on={"edited(text)": Rust("search_changed")}),
            W("HorizontalLayout", spacing="6px", alignment="start")[
                W("Chip", header='for f[i] in ["All", "Mine", "Due soon"]', text="f", selected="root.filter == i",
                  tint=ACCENT, y="(parent.height - self.height) / 2",
                  on={"clicked": "root.filter = i; root.filter_changed(i);"}),
            ],
            W("Rectangle", horizontal_stretch=f"{C} ? 0 : 1"),
        ],
        W("BoardView", "board_view", header="if root.has_board", columns="root.columns", compact=C,
          current="<=> root.board_column", vertical_stretch="1",
          on={"card-clicked(id)": Rust("card_clicked"),
              "card-moved(id, column, index)": Rust("card_moved"),
              "add-card(column)": Rust("add_card"),
              "column-clicked(column)": Rust("column_clicked")}),
        W("VerticalLayout", header="if !root.has_board", alignment="center", spacing="12px", vertical_stretch="1")[
            W("Text", text=q("Pick a board on the Boards page, or make one."), font_size="14px", color=MUTED,
              horizontal_alignment="center"),
            W("HorizontalLayout", alignment="center")[
                button("empty_new_board", q("New board"), Rust("new_board"), primary=True, icon=I("plus")),
            ],
        ],
    ])

    work_page = page(2, "work_page", "My work", "root.tasks_note", body=[
        card("work_card", None,
             W("TaskRow", header="for t in root.tasks", task="t",
               on={"clicked(board, id)": Rust("task_clicked")}),
             W("Text", header="if root.tasks.length == 0",
               text=q("Nothing's yours yet. Cards you're on show up here, soonest first."), font_size="13px",
               color=MUTED, wrap="word-wrap")),
    ])

    settings_page = page(3, "set_page", "Settings", q("You, where boards are kept, and your data"), body=[
        card("you_card", "You",
             field("Your name (on cards you add, and to find yours)",
                   line_edit("s_name_edit", "s_name", "Your name")),
             W("HorizontalLayout", alignment="end")[
                 button("save_name_btn", q("Save"), Rust("save_settings"), primary=True, icon=I("check")),
             ]),
        card("sync_card", "Where boards are kept",
             W("Text", text=q("Each board is a file. Keep them in a folder Dropbox, iCloud Drive, OneDrive or Syncthing syncs, and everyone with that folder shares the boards: changes merge card by card."),
               font_size="13px", color=MUTED, wrap="word-wrap"),
             W("Rectangle", background="#f8fafc", border_radius="10px", border_width="1px", border_color=LINE)[
                 W("HorizontalLayout", padding="12px", spacing="10px")[
                     W("Image", source="root.syncing ? " + I("folder-sync") + " : " + I("hard-drive"),
                       colorize=ACCENT, width="20px", height="20px", y="(parent.height - self.height) / 2"),
                     W("VerticalLayout", spacing="2px", horizontal_stretch="1")[
                         W("Text", text="root.sync_dir", font_size="13px", font_weight="600", color=INK,
                           overflow="elide"),
                         W("Text", text="root.sync_note", font_size="12px", color=MUTED, wrap="word-wrap"),
                     ],
                 ],
             ],
             W("FlexboxLayout", spacing="8px")[
                 button("choose_sync_btn", q("Choose a folder"), Rust("choose_sync"), icon=I("folder-open")),
                 button("use_local_btn", q("Keep on this device"), Rust("use_local"), icon=I("hard-drive"),
                        header="if root.syncing"),
                 button("sync_now_btn", q("Check for changes"), Rust("sync_now"), icon=I("refresh-cw")),
             ]),
        card("data_card", "Your data",
             W("FlexboxLayout", spacing="8px")[
                 button("export_btn", q("Export board as Markdown"), Rust("export_markdown"), icon=I("download")),
                 button("sample_btn", q("Load sample boards"), Rust("load_sample"), icon=I("sparkles")),
                 button("delete_all_btn", 'root.delete_armed ? "Press again to delete every board" : "Delete all boards"',
                        Rust("delete_all"), danger=True, icon=I("trash-2")),
             ]),
    ])

    for p in [boards_page, board_page, work_page, settings_page]:
        ui.add("nav", p)

    # The card panel: at the right on a desktop, the whole window on a phone.
    panel_w = "min(460px, parent.width)"
    ui.add("#", W("Rectangle", "panel_scrim", header="if root.panel", background="#0f172a40")[
        W("TouchArea", on={"clicked": Rust("close_card")}),
        W("Rectangle", "panel_box", background="#ffffff", width=f"{C} ? parent.width : {panel_w}",
          height="parent.height", x="parent.width - self.width", drop_shadow_blur="24px",
          drop_shadow_color="#0f172a33")[
            W("TouchArea"),
            W("VerticalLayout")[
                W("HorizontalLayout", padding="14px", padding_left="20px", spacing="8px",
                  padding_top=f"14px + ({C} ? root.safe-area-insets.top : 0px)")[
                    W("Text", text='root.k_existing ? "Card" : "New card"', font_size="13px", font_weight="700",
                      color=MUTED, vertical_alignment="center", horizontal_stretch="1"),
                    button("k_prev", q(""), "root.move-card(-1);", icon=I("arrow-left"), header="if root.k_existing"),
                    button("k_next", q(""), "root.move-card(1);", icon=I("arrow-right"), header="if root.k_existing"),
                    button("k_close", q(""), Rust("close_card"), icon=I("x")),
                ],
                W("Rectangle", height="1px", background=LINE),
                W("ScrollView", "panel_scroll", vertical_stretch="1")[
                    W("VerticalLayout", width="panel_scroll.visible-width", padding="20px", spacing="16px",
                      alignment="start")[
                        W("TextInput", "k_title_input", text="<=> root.k_title", font_size="20px", font_weight="700",
                          color=INK, wrap="word-wrap", single_line="false"),
                        W("GridLayout", spacing="12px")[
                            field("Column", W("ComboBox", "k_column_box", model="root.column_names",
                                              current_index="<=> root.k_column"), row="0", col="0"),
                            field("Who", W("ComboBox", "k_person_box", model="root.people_names",
                                           current_index="<=> root.k_person"), row="0", col="1"),
                            field("Due", W("HorizontalLayout", spacing="6px")[
                                line_edit("k_due_edit", "k_due", "No date"),
                                button("k_due_pick", q(""), "picker.show();", icon=I("calendar")),
                                button("k_due_clear", q(""), Rust("clear_due"), icon=I("x"), header='if root.k_due != ""'),
                            ], row="1", col="0", colspan="2"),
                        ],
                        field("Labels", W("FlexboxLayout", spacing="6px")[
                            W("Chip", header="for t in root.k_tags", text="t.name", selected="t.on", tint="t.color",
                              on={"clicked": "root.toggle-tag(t.id);"}),
                            W("Text", header="if root.k_tags.length == 0", text=q("Add labels in the board's settings."),
                              font_size="12px", color=MUTED),
                        ]),
                        field("Notes", W("TextEdit", "k_notes_edit", text="<=> root.k_notes", height="110px",
                                         wrap="word-wrap")),
                        W("VerticalLayout", spacing="8px")[
                            W("HorizontalLayout")[
                                W("Text", text=q("Checklist"), font_size="12px", font_weight="600", color="#475569",
                                  horizontal_stretch="1"),
                                W("Text", text="root.k_check_note", font_size="12px", color=MUTED),
                            ],
                            W("Rectangle", height="6px", border_radius="3px", background="#ede9fe")[
                                W("Rectangle", x="0px", height="parent.height", border_radius="3px",
                                  width="parent.width * root.k_progress", background=ACCENT),
                            ],
                            W("CheckRow", header="for c in root.k_checks", item="c",
                              on={"toggled(id)": Rust("toggle_check"), "removed(id)": Rust("remove_check")}),
                            W("HorizontalLayout", spacing="6px")[
                                W("LineEdit", "k_new_item_edit", text="<=> root.k_new_item",
                                  placeholder_text=q("Add an item"), on={"accepted(text)": Rust("add_check")}),
                                button("k_add_item", q(""), Rust("add_check"), icon=I("plus")),
                            ],
                        ],
                        W("Text", text="root.k_meta", font_size="11px", color=MUTED, wrap="word-wrap"),
                    ],
                ],
                W("Rectangle", height="1px", background=LINE),
                W("HorizontalLayout", padding="14px", spacing="8px", alignment="end",
                  padding_bottom=f"14px + ({C} ? root.safe-area-insets.bottom : 0px)")[
                    button("k_delete", q("Delete"), Rust("delete_card"), danger=True, icon=I("trash-2"),
                           header="if root.k_existing"),
                    W("Rectangle", horizontal_stretch="1"),
                    button("k_save", 'root.k_existing ? "Save" : "Add card"', Rust("save_card"), primary=True,
                           icon=I("check")),
                ],
            ],
        ],
    ])

    # The sheet: a new board, a board's settings, a column.
    def part_(kind, *children):
        return W("VerticalLayout", f"sheet_{kind}", header=f'if root.sheet == "{kind}"', spacing="12px")[children]

    color_row = W("HorizontalLayout", spacing="8px", alignment="start")[
        W("Rectangle", header="for c[i] in root.colors", width="28px", height="28px", border_radius="14px",
          background="c", border_width="root.b_color == i ? 3px : 0px", border_color=INK)[
            W("TouchArea", mouse_cursor="pointer", on={"clicked": "root.b_color = i;"}),
        ],
    ]
    ui.add("#", W("Rectangle", "scrim", header='if root.sheet != ""', background="#0f172a80")[
        W("TouchArea", on={"clicked": 'root.sheet = ""; root.sheet_error = "";'}),
        W("Rectangle", "sheet_box", background="#ffffff", border_radius="16px",
          width="min(500px, parent.width - 24px)", height="min(self.preferred-height, parent.height - 40px)",
          x="(parent.width - self.width) / 2",
          y=f"{C} ? parent.height - self.height - 12px - root.safe-area-insets.bottom : (parent.height - self.height) / 2")[
            W("TouchArea"),
            W("VerticalLayout", padding="22px", spacing="14px")[
                W("HorizontalLayout", spacing="8px")[
                    W("Text", text="root.sheet_title", font_size="18px", font_weight="700", color=INK,
                      horizontal_stretch="1", vertical_alignment="center"),
                    button("sheet_close", q(""), 'root.sheet = ""; root.sheet_error = "";', icon=I("x")),
                ],
                W("Text", header='if root.sheet_error != ""', text="root.sheet_error", color=DANGER, font_size="13px",
                  wrap="word-wrap"),
                part_("newboard",
                      field("Name", line_edit("nb_name_edit", "b_name", "Website relaunch")),
                      field("Start with", W("ComboBox", "nb_template_box", model="root.templates",
                                            current_index="<=> root.b_template")),
                      field("Colour", color_row),
                      W("HorizontalLayout", alignment="end")[
                          button("nb_save", q("Make board"), Rust("save_board"), primary=True, icon=I("check")),
                      ]),
                part_("board",
                      field("Name", line_edit("b_name_edit", "b_name", "")),
                      field("Colour", W("HorizontalLayout", spacing="8px", alignment="start")[
                          W("Rectangle", header="for c[i] in root.colors", width="28px", height="28px",
                            border_radius="14px", background="c", border_width="root.b_color == i ? 3px : 0px",
                            border_color=INK)[
                              W("TouchArea", mouse_cursor="pointer", on={"clicked": "root.b_color = i;"}),
                          ],
                      ]),
                      field("People", W("VerticalLayout", spacing="4px")[
                          W("NameRow", header="for m in root.members", item="m",
                            on={"removed(id)": Rust("remove_member")}),
                          W("HorizontalLayout", spacing="6px")[
                              W("LineEdit", "b_member_edit", text="<=> root.b_new_member",
                                placeholder_text=q("Add a person"), on={"accepted(text)": Rust("add_member")}),
                              button("b_add_member", q(""), Rust("add_member"), icon=I("plus")),
                          ],
                      ]),
                      field("Labels", W("VerticalLayout", spacing="4px")[
                          W("NameRow", header="for l in root.labels", item="l",
                            on={"removed(id)": Rust("remove_label")}),
                          W("HorizontalLayout", spacing="6px")[
                              W("LineEdit", "b_label_edit", text="<=> root.b_new_label",
                                placeholder_text=q("Add a label"), on={"accepted(text)": Rust("add_label")}),
                              button("b_add_label", q(""), Rust("add_label"), icon=I("plus")),
                          ],
                      ]),
                      W("HorizontalLayout", spacing="8px")[
                          button("b_delete", 'root.delete_armed ? "Press again to delete" : "Delete board"',
                                 Rust("delete_board"), danger=True, icon=I("trash-2")),
                          W("Rectangle", horizontal_stretch="1"),
                          button("b_save", q("Save"), Rust("save_board"), primary=True, icon=I("check")),
                      ]),
                part_("column",
                      field("Name", line_edit("c_name_edit", "c_name", "In review")),
                      field("Limit (cards at once; empty for none)", line_edit("c_wip_edit", "c_wip", "")),
                      W("HorizontalLayout", spacing="8px")[
                          button("c_left", q("Move left"), "root.shift-column(-1);", icon=I("arrow-left")),
                          button("c_right", q("Move right"), "root.shift-column(1);", icon=I("arrow-right")),
                      ],
                      W("HorizontalLayout", spacing="8px")[
                          button("c_delete", q("Delete column"), Rust("delete_column"), danger=True, icon=I("trash-2")),
                          W("Rectangle", horizontal_stretch="1"),
                          button("c_save", q("Save"), Rust("save_column"), primary=True, icon=I("check")),
                      ]),
            ],
        ],
    ])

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
