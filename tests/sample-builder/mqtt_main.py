"""IoT Dashboard: the main window, made in the designer."""
from builder import Form, W, q, Rust

BG = "#f3f5f8"
INK = "#0f172a"
MUTED = "#64748b"
FAINT = "#94a3b8"
LINE = "#e2e8f0"
ACCENT = "#0284c7"
C = "root.compact"

TILES = ('[{ id: 1, kind: 0, title: "Living room", value: "21.4", unit: "°C", detail: "home/living/temperature · 3 s ago", spark: "M 0 20 L 20 18 L 40 14 L 60 12 L 80 9 L 100 7", color: #0284c7 }, '
         '{ id: 2, kind: 1, title: "Humidity", value: "48", unit: "%", detail: "home/living/humidity", arc: "M 10 50 A 40 40 0 0 1 50 10", level: 0.48, color: #14b8a6, low: "0", high: "100" }, '
         '{ id: 3, kind: 2, title: "Porch light", value: "On", detail: "home/porch/light", on: true, color: #f59e0b }, '
         '{ id: 4, kind: 3, title: "Kitchen dimmer", value: "60", unit: "%", detail: "home/kitchen/dimmer", level: 0.6, color: #8b5cf6 }]')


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


def field(label, *widget):
    return W("VerticalLayout", spacing="5px")[
        W("Text", text=q(label), font_size="12px", font_weight="600", color=MUTED), *widget]


def page_title(text, note):
    return W("VerticalLayout", spacing="2px", horizontal_stretch="1")[
        W("Text", text=q(text), font_size=f"{C} ? 22px : 26px", font_weight="700", color=INK),
        W("Text", text=note, font_size="13px", color=MUTED, overflow="elide"),
    ]


def build_main(ide, path):
    ui = Form(ide, path)
    ui.clear(props=())
    icons = {n: ui.icon(n) for n in [
        "layout-dashboard", "radio-tower", "bell", "settings", "plus", "pencil", "check", "trash-2", "send",
        "plug", "unplug", "sparkles", "x", "download", "upload", "search", "arrow-left"]}
    I = lambda n: icons[n]

    props = [
        ("compact", "bool", "self.width < 860px", "out"),
        ("page", "int", "0", "in-out"),
        ("toast", "string", q(""), "in-out"),
        # The connection
        ("status", "string", q("Connected to the demo home"), "in"),
        ("status_kind", "int", "1", "in"),
        # The dashboard
        ("tiles", "[TileItem]", TILES, "in"),
        ("editing", "bool", "false", "in-out"),
        ("dash_note", "string", q("4 tiles · updated 3 s ago"), "in"),
        # Explorer
        ("topics", "[TopicItem]", '[{ id: 1, topic: "home/living/temperature", payload: "21.4", meta: "38 · 2 s", fresh: true }, { id: 2, topic: "home/porch/light", payload: "ON", meta: "4 · 3 min" }]', "in"),
        ("topic_filter", "string", q(""), "in-out"),
        ("topics_note", "string", q("2 topics · 42 messages"), "in"),
        ("sel_topic", "string", q(""), "in-out"),
        ("sel_payload", "string", q("21.4"), "in"),
        ("sel_meta", "string", q("Retained · QoS 0 · 2 s ago"), "in"),
        ("pub_topic", "string", q(""), "in-out"),
        ("pub_payload", "string", q(""), "in-out"),
        ("pub_retain", "bool", "false", "in-out"),
        # Alerts
        ("alerts", "[AlertItem]", '[{ text: "Freezer is -2 °C", meta: "Today 14:02", active: true }]', "in"),
        ("alerts_note", "string", q("1 reading past its limit"), "in"),
        # Settings
        ("demo", "bool", "true", "in-out"),
        ("host", "string", q("test.mosquitto.org"), "in-out"),
        ("port", "string", q("1883"), "in-out"),
        ("tls", "bool", "false", "in-out"),
        ("user", "string", q(""), "in-out"),
        ("password", "string", q(""), "in-out"),
        ("client_id", "string", q(""), "in-out"),
        ("subscribe", "string", q("home/#"), "in-out"),
        ("ca_name", "string", q(""), "in"),
        ("settings_error", "string", q(""), "in-out"),
        # The tile sheet
        ("sheet", "bool", "false", "in-out"),
        ("t_existing", "bool", "false", "in-out"),
        ("t_kind", "int", "0", "in-out"),
        ("t_title", "string", q(""), "in-out"),
        ("t_topic", "string", q(""), "in-out"),
        ("t_field", "string", q(""), "in-out"),
        ("t_unit", "string", q(""), "in-out"),
        ("t_low", "string", q(""), "in-out"),
        ("t_high", "string", q(""), "in-out"),
        ("t_command", "string", q(""), "in-out"),
        ("t_on", "string", q("ON"), "in-out"),
        ("t_off", "string", q("OFF"), "in-out"),
        ("t_alert_above", "string", q(""), "in-out"),
        ("t_alert_below", "string", q(""), "in-out"),
        ("t_color", "int", "0", "in-out"),
        ("colors", "[color]", "[#0284c7, #14b8a6, #22c55e, #f59e0b, #ef4444, #8b5cf6, #ec4899, #64748b]", "in"),
        ("t_error", "string", q(""), "in-out"),
        ("delete_armed", "bool", "false", "in-out"),
    ]
    for name, ty, default, vis in props:
        ui.prop(name, ty, default, vis)

    for name, params in [
        ("page_changed", [("index", "int")]), ("tile_toggled", [("id", "int")]),
        ("tile_set", [("id", "int"), ("value", "float")]), ("tile_edit", [("id", "int")]), ("add_tile", []),
        ("save_tile", []), ("delete_tile", []), ("close_sheet", []), ("filter_changed", []),
        ("topic_clicked", [("id", "int")]), ("tile_from_topic", []), ("publish", []), ("clear_alerts", []),
        ("choose_ca", []), ("clear_ca", []), ("connect", []), ("disconnect", []), ("use_demo", []), ("export_dashboard", []), ("import_dashboard", []),
        ("reset_dashboard", []), ("tick", []),
    ]:
        ui.callback(name, params)

    ui.root(title=q("IoT Dashboard"), preferred_width="1280px", preferred_height="820px", min_width="360px",
            min_height="560px", background=BG, icon='@image-url("images/app-icon.svg")')
    ui.add("#", W("Timer", "ticker", interval="500ms", running="true", on={"triggered": Rust("tick")}))
    ui.add("#", W("Timer", "toast_timer", interval="3s", running='root.toast != ""', on={"triggered": 'root.toast = "";'}))

    ui.add("#", W("AdaptiveNav"))
    ui.x("designer.remove_widget", widget="home")
    ui.x("designer.remove_widget", widget="settings")
    for k, v in dict(
        title=q("IoT Dashboard"), subtitle="root.status", logo='@image-url("images/app-icon.svg")',
        pages='["Dashboard", "Explorer", "Alerts", "Settings"]',
        icons=f'[{I("layout-dashboard")}, {I("radio-tower")}, {I("bell")}, {I("settings")}]',
        current="<=> root.page", sidebar_background=INK, sidebar_foreground="#cbd5e1",
        selected_background="#1e293b", selected_foreground="#ffffff", accent="#38bdf8", sidebar_width="220px",
        content_background=BG,
    ).items():
        ui.set("nav", k, v)
    ui.handler("nav", "page-changed(index)", Rust("page_changed"))

    pad = f"{C} ? 14px : 28px"
    status_pill = W("Rectangle", "status_pill", height="28px", border_radius="14px",
                    width="pill_row.preferred-width + 20px", y="(parent.height - self.height) / 2",
                    background="root.status_kind == 1 ? #dcfce7 : root.status_kind == 2 ? #fef3c7 : #fee2e2")[
        W("HorizontalLayout", "pill_row", x="10px", spacing="6px")[
            W("Rectangle", width="8px", height="8px", border_radius="4px", y="(parent.height - self.height) / 2",
              background="root.status_kind == 1 ? #16a34a : root.status_kind == 2 ? #d97706 : #dc2626"),
            W("Text", text="root.status", font_size="12px", font_weight="600", vertical_alignment="center",
              color="root.status_kind == 1 ? #166534 : root.status_kind == 2 ? #92400e : #991b1b"),
        ],
    ]

    dash = W("ScrollView", "dash_scroll", header="if nav.current == 0")[
        W("VerticalLayout", width="dash_scroll.visible-width", padding=pad, spacing="18px", alignment="start")[
            W("HorizontalLayout", spacing="10px")[
                page_title("Dashboard", "root.dash_note"),
                W("HorizontalLayout", header=f"if !{C}", spacing="10px")[status_pill],
                button("add_btn", 'root.compact ? "" : "Add tile"', Rust("add_tile"), primary=True, icon=I("plus"),
                       y="(parent.height - self.height) / 2"),
                button("edit_btn", 'root.editing ? (root.compact ? "" : "Done") : (root.compact ? "" : "Edit")',
                       "root.editing = !root.editing;", icon='root.editing ? ' + I("check") + ' : ' + I("pencil"),
                       y="(parent.height - self.height) / 2"),
            ],
            W("FlexboxLayout", "tile_grid", spacing="16px")[
                W("Tile", header="for t in root.tiles", tile="t", editing="root.editing",
                  width=f"{C} ? tile_grid.width : max(240px, (tile_grid.width - 32px) / 3)",
                  on={"toggled(id)": Rust("tile_toggled"), "set(id, value)": Rust("tile_set"),
                      "edit(id)": Rust("tile_edit")}),
            ],
            W("VerticalLayout", header="if root.tiles.length == 0", spacing="10px", padding_top="40px")[
                W("Text", text=q("No tiles yet. Add one, or pick a topic in the Explorer and make a tile from it."),
                  font_size="14px", color=MUTED, horizontal_alignment="center", wrap="word-wrap"),
            ],
            W("Text", header="if root.editing", text=q("Editing: press ••• on a tile to change it."),
              font_size="12px", color=MUTED),
        ],
    ]

    explorer = W("VerticalLayout", "explorer", header="if nav.current == 1", padding=pad, spacing="14px")[
        W("HorizontalLayout", spacing="10px")[page_title("Explorer", "root.topics_note")],
        W("HorizontalLayout", spacing="16px", vertical_stretch="1")[
            W("VerticalLayout", header=f'if !{C} || root.sel_topic == ""', spacing="10px", horizontal_stretch="1")[
                W("LineEdit", "topic_search", text="<=> root.topic_filter", placeholder_text=q("Filter topics"),
                  on={"edited(text)": Rust("filter_changed")}),
                W("Rectangle", background="#ffffff", border_radius="12px", border_width="1px", border_color=LINE,
                  vertical_stretch="1")[
                    W("ListView", "topic_list")[
                        W("TopicRow", header="for t in root.topics", item="t", on={"clicked(id)": Rust("topic_clicked")}),
                    ],
                ],
            ],
            W("VerticalLayout", header=f"if !{C} || root.sel_topic != \"\"", spacing="12px",
              min_width=f"{C} ? 0px : 360px", max_width=f"{C} ? 100000px : 360px", horizontal_stretch=f"{C} ? 1 : 0")[
                W("HorizontalLayout", header=f"if {C}")[
                    button("topics_back", q("Topics"), 'root.sel-topic = "";', icon=I("arrow-left")),
                    W("Rectangle", horizontal_stretch="1"),
                ],
                panel("topic_card",
                      W("Text", text=q("TOPIC"), font_size="11px", font_weight="700", color=FAINT),
                      W("Text", text='root.sel_topic == "" ? "Pick a topic" : root.sel_topic', font_size="14px",
                        font_weight="600", color=INK, wrap="word-wrap", font_family=q("monospace")),
                      W("Text", text="root.sel_meta", font_size="12px", color=MUTED),
                      W("Rectangle", background="#f8fafc", border_radius="8px", border_width="1px", border_color=LINE)[
                          W("VerticalLayout", padding="10px")[
                              W("Text", text="root.sel_payload", font_size="12px", color=INK, wrap="word-wrap",
                                font_family=q("monospace"), max_lines="16"),
                          ],
                      ],
                      button("tile_topic_btn", q("Make a tile from it"), Rust("tile_from_topic"), icon=I("plus"),
                             enabled='root.sel_topic != ""')),
                panel("publish_card",
                      W("Text", text=q("PUBLISH"), font_size="11px", font_weight="700", color=FAINT),
                      W("LineEdit", text="<=> root.pub_topic", placeholder_text=q("Topic")),
                      W("TextEdit", text="<=> root.pub_payload", height="80px", wrap="word-wrap"),
                      W("HorizontalLayout", spacing="10px")[
                          W("CheckBox", text=q("Retain"), checked="<=> root.pub_retain", horizontal_stretch="1"),
                          button("pub_btn", q("Send"), Rust("publish"), primary=True, icon=I("send")),
                      ]),
            ],
        ],
    ]

    alerts = W("ScrollView", "alert_scroll", header="if nav.current == 2")[
        W("VerticalLayout", width="alert_scroll.visible-width", padding=pad, spacing="16px", alignment="start")[
            W("HorizontalLayout", spacing="10px")[
                page_title("Alerts", "root.alerts_note"),
                button("clear_btn", q("Clear"), Rust("clear_alerts"), y="(parent.height - self.height) / 2"),
            ],
            W("Text", text=q("Set limits on a tile (Edit › •••): when a reading goes past one, it shows here and as a notification."),
              font_size="13px", color=MUTED, wrap="word-wrap"),
            W("Rectangle", background="#ffffff", border_radius="14px", border_width="1px", border_color=LINE)[
                W("VerticalLayout", padding="8px", spacing="2px")[
                    W("AlertRow", header="for a in root.alerts", item="a"),
                    W("Text", header="if root.alerts.length == 0", text=q("All quiet."), font_size="13px",
                      color=MUTED, horizontal_alignment="center"),
                ],
            ],
        ],
    ]

    settings = W("ScrollView", "set_scroll", header="if nav.current == 3")[
        W("VerticalLayout", width="set_scroll.visible-width", padding=pad, spacing="16px", alignment="start")[
            W("HorizontalLayout")[page_title("Settings", "root.status")],
            panel("demo_card",
                  W("Text", text=q("Demo home"), font_size="15px", font_weight="700", color=INK),
                  W("Text", text=q("A simulated house sends readings (temperatures, humidity, power, doors) and obeys its switches, with no broker. Good for trying the app."),
                    font_size="13px", color=MUTED, wrap="word-wrap"),
                  button("demo_btn", 'root.demo ? "Using the demo home" : "Use the demo home"', Rust("use_demo"),
                         icon=I("sparkles"), enabled="!root.demo")),
            panel("broker_card",
                  W("Text", text=q("Your broker"), font_size="15px", font_weight="700", color=INK),
                  W("Text", text=q("Any MQTT 3.1.1 broker: Mosquitto, EMQX, HiveMQ, Home Assistant's. TLS for brokers on the internet."),
                    font_size="13px", color=MUTED, wrap="word-wrap"),
                  W("FlexboxLayout", spacing="12px")[
                      W("VerticalLayout", width=f"{C} ? parent.width : 320px")[field("Host", W("LineEdit", text="<=> root.host", placeholder_text=q("broker.example.com")))],
                      W("VerticalLayout", width="110px")[field("Port", W("LineEdit", text="<=> root.port", input_type="InputType.number"))],
                      W("VerticalLayout", width="120px", alignment="end")[W("CheckBox", text=q("TLS"), checked="<=> root.tls", height="32px")],
                  ],
                  W("FlexboxLayout", spacing="12px")[
                      W("VerticalLayout", width=f"{C} ? parent.width : 220px")[field("User name", W("LineEdit", text="<=> root.user"))],
                      W("VerticalLayout", width=f"{C} ? parent.width : 220px")[field("Password", W("LineEdit", text="<=> root.password", input_type="InputType.password"))],
                      W("VerticalLayout", width=f"{C} ? parent.width : 220px")[field("Client id (empty: made up)", W("LineEdit", text="<=> root.client_id"))],
                  ],
                  W("HorizontalLayout", header="if root.tls", spacing="8px")[
                      W("Text", text='root.ca_name == "" ? "Certificate: trusted by this system" : "Certificate authority: " + root.ca_name',
                        font_size="13px", color=MUTED, vertical_alignment="center", horizontal_stretch="1", overflow="elide"),
                      button("ca_btn", q("Choose a CA file"), Rust("choose_ca")),
                      button("ca_clear", q(""), Rust("clear_ca"), icon=I("x"), header='if root.ca_name != ""'),
                  ],
                  field("Topics to follow (comma between)", W("LineEdit", text="<=> root.subscribe", placeholder_text=q("home/#, sensors/+/state"))),
                  W("Text", header='if root.settings_error != ""', text="root.settings_error", font_size="13px",
                    color="#dc2626", wrap="word-wrap"),
                  W("HorizontalLayout", spacing="8px", alignment="start")[
                      button("connect_btn", q("Connect"), Rust("connect"), primary=True, icon=I("plug")),
                      button("disconnect_btn", q("Disconnect"), Rust("disconnect"), icon=I("unplug"),
                             enabled="!root.demo && root.status_kind != 0"),
                  ]),
            panel("dash_card",
                  W("Text", text=q("The dashboard"), font_size="15px", font_weight="700", color=INK),
                  W("Text", text=q("Save the tiles to a file to share them or keep a copy; open one to use it here."),
                    font_size="13px", color=MUTED, wrap="word-wrap"),
                  W("FlexboxLayout", spacing="8px")[
                      button("export_btn", q("Save to a file"), Rust("export_dashboard"), icon=I("download")),
                      button("import_btn", q("Open a file"), Rust("import_dashboard"), icon=I("upload")),
                      button("reset_btn", 'root.delete_armed ? "Press again to reset" : "Start again"',
                             Rust("reset_dashboard"), danger=True, icon=I("trash-2")),
                  ]),
        ],
    ]

    for pg in [dash, explorer, alerts, settings]:
        ui.add("nav", pg)

    # The tile sheet: a panel at the side; the whole screen on a phone.
    sheet = W("Rectangle", "sheet_scrim", header="if root.sheet", background="#0f172a66")[
        W("TouchArea", on={"clicked": Rust("close_sheet")}),
        W("Rectangle", "sheet_box", x=f"{C} ? 0px : parent.width - self.width", y="0",
          width=f"{C} ? parent.width : 420px", height="parent.height", background="#ffffff")[
            W("TouchArea"),
            W("ScrollView", "sheet_scroll", width="parent.width", height="parent.height")[
                W("VerticalLayout", width="sheet_scroll.visible-width", padding="20px",
                  padding_top="20px + root.safe-area-insets.top", spacing="14px", alignment="start")[
                    W("HorizontalLayout")[
                        W("Text", text='root.t_existing ? "Tile" : "New tile"', font_size="20px", font_weight="700",
                          color=INK, horizontal_stretch="1", vertical_alignment="center"),
                        button("sheet_close", q(""), Rust("close_sheet"), icon=I("x")),
                    ],
                    field("Shows", W("ComboBox", model='["A value and its history", "A gauge", "A switch", "A slider", "Text"]',
                                      current_index="<=> root.t_kind")),
                    field("Name", W("LineEdit", text="<=> root.t_title", placeholder_text=q("Living room"))),
                    field("Topic", W("LineEdit", text="<=> root.t_topic", placeholder_text=q("home/living/temperature"))),
                    field("Field, for JSON messages (empty: the whole message)",
                          W("LineEdit", text="<=> root.t_field", placeholder_text=q("temperature or sensor.temp"))),
                    W("VerticalLayout", header="if root.t_kind != 4", spacing="14px")[
                        field("Unit", W("LineEdit", text="<=> root.t_unit", placeholder_text=q("°C"))),
                        W("HorizontalLayout", spacing="10px")[
                            field("Low", W("LineEdit", text="<=> root.t_low", placeholder_text=q("0"))),
                            field("High", W("LineEdit", text="<=> root.t_high", placeholder_text=q("100"))),
                        ],
                    ],
                    W("VerticalLayout", header="if root.t_kind == 2 || root.t_kind == 3", spacing="10px")[
                        field("Send to (empty: the same topic)", W("LineEdit", text="<=> root.t_command",
                                                                   placeholder_text=q("home/porch/light/set"))),
                        W("HorizontalLayout", header="if root.t_kind == 2", spacing="10px")[
                            field("On is", W("LineEdit", text="<=> root.t_on")),
                            field("Off is", W("LineEdit", text="<=> root.t_off")),
                        ],
                    ],
                    W("HorizontalLayout", header="if root.t_kind <= 1", spacing="10px")[
                        field("Alert above", W("LineEdit", text="<=> root.t_alert_above")),
                        field("Alert below", W("LineEdit", text="<=> root.t_alert_below")),
                    ],
                    field("Colour", W("HorizontalLayout", spacing="8px", alignment="start")[
                        W("Rectangle", header="for c[i] in root.colors", width="28px", height="28px", border_radius="14px",
                          background="c", border_width="root.t_color == i ? 3px : 0px", border_color=INK)[
                            W("TouchArea", mouse_cursor="pointer", on={"clicked": "root.t-color = i;"}),
                        ],
                    ]),
                    W("Text", header='if root.t_error != ""', text="root.t_error", font_size="13px", color="#dc2626",
                      wrap="word-wrap"),
                    W("HorizontalLayout", spacing="8px")[
                        button("tile_save", q("Save"), Rust("save_tile"), primary=True, icon=I("check")),
                        W("Rectangle", horizontal_stretch="1"),
                        button("tile_delete", 'root.delete_armed ? "Press again" : "Delete"', Rust("delete_tile"),
                               danger=True, icon=I("trash-2"), header="if root.t_existing"),
                    ],
                ],
            ],
        ],
    ]
    ui.add("#", sheet)

    ui.add("#", W("Rectangle", "toast_box", header='if root.toast != ""', background=INK, border_radius="10px",
                  width="min(self.preferred-width, parent.width - 32px)", height="44px",
                  x="(parent.width - self.width) / 2",
                  y=f"parent.height - self.height - ({C} ? 80px : 24px) - root.safe-area-insets.bottom")[
        W("HorizontalLayout", padding_left="16px", padding_right="16px")[
            W("Text", text="root.toast", color="#ffffff", font_size="13px", vertical_alignment="center", overflow="elide"),
        ],
    ])
    ui.save()
    return ui
