"""Time & Invoices: the main window, made in the designer."""
from builder import Form, W, q, Rust

INK = "#0f172a"
MUTED = "#64748b"
LINE = "#e6e8f0"
ACCENT = "#4f46e5"
BG = "#f4f5fa"
DANGER = "#dc2626"

C = "root.compact"


def page(nav_index, id, title, subtitle, actions=(), body=()):
    """A page in the navigation: it scrolls, with a heading line and its actions."""
    scroll = f"{id}_scroll"
    return W("ScrollView", scroll, header=f"if nav.current == {nav_index}")[
        W("VerticalLayout", id, width=f"{scroll}.visible-width",
          min_height=f"{scroll}.visible-height",
          padding=f"{C} ? 14px : 28px", padding_top=f"{C} ? 14px : 26px",
          spacing=f"{C} ? 14px : 20px", alignment="start")[
            W("HorizontalLayout", f"{id}_head", spacing="12px")[
                W("VerticalLayout", alignment="center", spacing="2px", horizontal_stretch="1")[
                    W("Text", text=q(title), font_size=f"{C} ? 22px : 26px", font_weight="700", color=INK),
                    W("Text", text=subtitle, font_size="13px", color=MUTED, overflow="elide"),
                ],
                W("VerticalLayout", alignment="center")[
                    W("HorizontalLayout", spacing="8px")[actions],
                ] if actions else None,
            ],
            *body,
        ]
    ]


def button(id, text, on, primary=False, icon=None, danger=False, **props):
    p = dict(text=text, **props)
    p.pop("y", None)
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


def build_main(ide, path):
    ui = Form(ide, path)
    ui.clear(props=())

    icons = {n: ui.icon(n) for n in [
        "layout-dashboard", "timer", "file-text", "users", "settings", "play", "square", "plus",
        "chevron-left", "chevron-right", "arrow-left", "download", "printer", "mail", "send",
        "check", "trash-2", "pencil", "x", "clock", "wallet", "triangle-alert", "circle-check",
        "receipt", "image", "database", "briefcase"]}
    I = lambda n: icons[n]

    # What the window shares with Rust.
    ui.struct("InvoiceView", [("number", "string"), ("client", "string"), ("client_address", "string"),
                              ("client_email", "string"), ("issued", "string"), ("due", "string"),
                              ("status", "string"), ("tint", "color"), ("subtotal", "string"),
                              ("tax_label", "string"), ("tax", "string"), ("discount", "string"),
                              ("total", "string"), ("notes", "string"), ("paid_on", "string"),
                              ("editable", "bool"), ("from_name", "string"), ("from_address", "string")])

    props = [
        ("compact", "bool", "self.width < 800px", "out"),
        ("page", "int", "0", "in-out"),
        ("today", "string", q("Monday, December 8"), "in"),
        ("business", "string", q("Studio Nine"), "in"),
        ("toast", "string", q(""), "in-out"),
        # The timer
        ("timer_running", "bool", "false", "in-out"),
        ("timer_project", "int", "0", "in-out"),
        ("timer_note", "string", q(""), "in-out"),
        ("timer_text", "string", q("0:00:00"), "in"),
        ("timer_label", "string", q("Northwind Traders · Website redesign"), "in"),
        ("project_names", "[string]", '["Northwind Traders · Website redesign", "Acme Co · Brand refresh"]', "in"),
        # Dashboard
        ("stat_week", "string", q("23.5 h"), "in"),
        ("stat_week_note", "string", q("of 32 h goal"), "in"),
        ("stat_unbilled", "string", q("$2,480"), "in"),
        ("stat_unbilled_note", "string", q("18.5 h not invoiced"), "in"),
        ("stat_outstanding", "string", q("$6,140"), "in"),
        ("stat_outstanding_note", "string", q("3 invoices, 1 overdue"), "in"),
        ("stat_paid", "string", q("$41,920"), "in"),
        ("stat_paid_note", "string", q("paid this year"), "in"),
        ("bars", "[Bar]", '[{ label: "Jul", value: 0.45, amount: "$3.1k" }, { label: "Aug", value: 0.7, amount: "$4.8k" }, { label: "Sep", value: 0.55, amount: "$3.8k" }, { label: "Oct", value: 0.9, amount: "$6.2k" }, { label: "Nov", value: 0.62, amount: "$4.3k" }, { label: "Dec", value: 0.3, amount: "$2.1k", current: true }]', "in"),
        ("chart_note", "string", q("Paid by month, last 6 months"), "in"),
        ("due_soon", "[InvoiceItem]", '[{ id: 2, number: "INV-2026-012", client: "Acme Co", due: "Nov 30", amount: "$1,900.00", status: "Overdue", tint: #dc2626 }]', "in"),
        ("recent", "[Entry]", '[{ id: 1, project: "Website redesign", client: "Northwind Traders", color: #6366f1, note: "Homepage layout", duration: "2:15", amount: "$213.75", billable: true }, { id: 2, project: "Brand refresh", client: "Acme Co", color: #f59e0b, note: "Logo concepts", duration: "1:30", amount: "$180.00", billable: true }]', "in"),
        # Time
        ("week_label", "string", q("Dec 8 – 14, 2026"), "in"),
        ("week_total", "string", q("23:30"), "in"),
        ("entries", "[Entry]", '[{ header: true, day: "TODAY", total: "3:45" }, { id: 1, project: "Website redesign", client: "Northwind Traders", color: #6366f1, note: "Homepage layout", duration: "2:15", amount: "$213.75", billable: true }, { id: 2, project: "Brand refresh", client: "Acme Co", color: #f59e0b, note: "Logo concepts", duration: "1:30", amount: "$180.00", billable: true, billed: true }]', "in"),
        # Invoices
        ("invoice_filter", "int", "0", "in-out"),
        ("invoice_summary", "string", q("3 unpaid · $6,140 outstanding"), "in"),
        ("invoices", "[InvoiceItem]", '[{ id: 1, number: "INV-2026-014", client: "Northwind Traders", due: "Dec 22", amount: "$3,240.00", status: "Sent", tint: #d97706, selected: true }, { id: 2, number: "INV-2026-013", client: "Acme Co", due: "Nov 30", amount: "$1,900.00", status: "Overdue", tint: #dc2626 }, { id: 3, number: "INV-2026-012", client: "Globex", due: "Nov 20", amount: "$4,410.00", status: "Paid", tint: #059669 }]', "in"),
        ("inv_open", "bool", "false", "in-out"),
        ("inv_selected", "int", "1", "in-out"),
        ("inv", "InvoiceView", '{ number: "INV-2026-014", client: "Northwind Traders", client_address: "12 Harbour Street\\nSeattle, WA 98101", client_email: "accounts@northwind.example", issued: "Dec 8, 2026", due: "Dec 22, 2026", status: "Sent", tint: #d97706, subtotal: "$3,000.00", tax_label: "Tax (8%)", tax: "$240.00", discount: "", total: "$3,240.00", notes: "Thank you for your business.", from_name: "Studio Nine", from_address: "4 Elm Row, Portland, OR" }', "in"),
        ("lines", "[Line]", '[{ id: 1, description: "Website redesign: design and build", qty: "24.5", rate: "$95.00", amount: "$2,327.50" }, { id: 2, description: "Hosting setup", qty: "1", rate: "$672.50", amount: "$672.50" }]', "in"),
        # Clients
        ("clients", "[ClientItem]", '[{ id: 1, name: "Northwind Traders", initials: "NT", color: #0ea5e9, detail: "2 projects · $95/h", amount: "$1,240", selected: true }, { id: 2, name: "Acme Co", initials: "AC", color: #f59e0b, detail: "1 project · $120/h", amount: "$480" }]', "in"),
        ("clients_note", "string", q("2 clients"), "in"),
        ("client_open", "bool", "false", "in-out"),
        ("client_selected", "int", "1", "in-out"),
        ("c_name", "string", q("Northwind Traders"), "in-out"),
        ("c_contact", "string", q("Dana Reyes"), "in-out"),
        ("c_email", "string", q("accounts@northwind.example"), "in-out"),
        ("c_address", "string", q("12 Harbour Street\nSeattle, WA 98101"), "in-out"),
        ("c_currency", "int", "0", "in-out"),
        ("c_rate", "string", q("95"), "in-out"),
        ("c_terms", "string", q("14"), "in-out"),
        ("c_tax", "string", q("8"), "in-out"),
        ("c_hours", "string", q("41.5 h"), "in"),
        ("c_unbilled", "string", q("$1,240"), "in"),
        ("c_outstanding", "string", q("$3,240"), "in"),
        ("client_projects", "[ClientItem]", '[{ id: 1, name: "Website redesign", initials: "WR", color: #6366f1, detail: "$95/h · 28.5 of 40 h", amount: "" }]', "in"),
        ("currencies", "[string]", '["USD", "EUR", "GBP", "INR", "CAD", "AUD", "JPY", "CHF"]', "in"),
        ("client_names", "[string]", '["Northwind Traders", "Acme Co"]', "in"),
        # Settings
        ("s_name", "string", q("Studio Nine"), "in-out"),
        ("s_email", "string", q("hello@studionine.example"), "in-out"),
        ("s_phone", "string", q(""), "in-out"),
        ("s_address", "string", q("4 Elm Row\nPortland, OR 97204"), "in-out"),
        ("s_tax_id", "string", q(""), "in-out"),
        ("s_payment", "string", q("Bank transfer to 12-3456-7890123"), "in-out"),
        ("s_prefix", "string", q("INV-"), "in-out"),
        ("s_next", "string", q("15"), "in-out"),
        ("s_terms", "string", q("14"), "in-out"),
        ("s_tax", "string", q("0"), "in-out"),
        ("s_rate", "string", q("90"), "in-out"),
        ("s_currency", "int", "0", "in-out"),
        ("s_goal", "string", q("32"), "in-out"),
        ("logo", "image", None, "in"),
        ("has_logo", "bool", "false", "in"),
        ("delete_armed", "bool", "false", "in-out"),
        # The sheet (a dialog over the page: a panel from the bottom on a phone)
        ("sheet", "string", q(""), "in-out"),
        ("sheet_title", "string", q(""), "in"),
        ("sheet_error", "string", q(""), "in-out"),
        ("e_date", "string", q(""), "in-out"),
        ("e_project", "int", "0", "in-out"),
        ("e_hours", "string", q(""), "in-out"),
        ("e_note", "string", q(""), "in-out"),
        ("e_billable", "bool", "true", "in-out"),
        ("e_existing", "bool", "false", "in-out"),
        ("p_name", "string", q(""), "in-out"),
        ("p_rate", "string", q(""), "in-out"),
        ("p_budget", "string", q(""), "in-out"),
        ("p_existing", "bool", "false", "in-out"),
        ("n_client", "int", "0", "in-out"),
        ("n_from", "string", q(""), "in-out"),
        ("n_to", "string", q(""), "in-out"),
        ("n_preview", "string", q(""), "in"),
        ("l_desc", "string", q(""), "in-out"),
        ("l_qty", "string", q("1"), "in-out"),
        ("l_rate", "string", q(""), "in-out"),
        ("d_issued", "string", q(""), "in-out"),
        ("d_due", "string", q(""), "in-out"),
        ("d_tax", "string", q(""), "in-out"),
        ("d_discount", "string", q(""), "in-out"),
        ("d_notes", "string", q(""), "in-out"),
        ("date_target", "string", q(""), "in-out"),
    ]
    for name, ty, default, vis in props:
        ui.prop(name, ty, default, vis)

    for name, params in [
        ("page_changed", [("index", "int")]), ("timer_toggle", []), ("tick", []),
        ("prev_week", []), ("next_week", []), ("this_week", []), ("entry_clicked", [("id", "int")]),
        ("new_entry", []), ("save_entry", []), ("delete_entry", []),
        ("date_picked", [("year", "int"), ("month", "int"), ("day", "int")]),
        ("filter_changed", [("index", "int")]), ("invoice_clicked", [("id", "int")]),
        ("new_invoice", []), ("invoice_client_changed", []), ("create_invoice", []),
        ("mark_sent", []), ("mark_paid", []), ("export_pdf", []), ("print_invoice", []),
        ("email_invoice", []), ("delete_invoice", []), ("edit_invoice", []), ("save_invoice", []),
        ("add_line", []), ("save_line", []), ("remove_line", [("id", "int")]),
        ("client_clicked", [("id", "int")]), ("new_client", []), ("save_client", []),
        ("delete_client", []), ("new_project", []), ("project_clicked", [("id", "int")]),
        ("save_project", []), ("archive_project", []),
        ("save_settings", []), ("choose_logo", []), ("remove_logo", []), ("export_csv", []),
        ("backup", []), ("load_sample", []), ("delete_all", []),
    ]:
        ui.callback(name, params)

    ui.root(title=q("Time & Invoices"), preferred_width="1200px", preferred_height="800px",
            min_width="360px", min_height="560px", background=BG, icon='@image-url("images/app-icon.svg")')

    # Non-visual: the timer's tick, the toast's timeout, the date picker.
    ui.add("#", W("Timer", "ticker", interval="1s", running="root.timer_running", on={"triggered": Rust("tick")}))
    ui.add("#", W("Timer", "toast_timer", interval="3s", running='root.toast != ""',
                  on={"triggered": 'root.toast = "";'}))
    ui.add("#", W("DatePickerPopup", "picker", title=q("Date"), x="(parent.width - 360px) / 2", y="80px",
                  on={"accepted(date)": "root.date_picked(date.year, date.month, date.day); picker.close();",
                      "canceled": "picker.close();"}))

    # The navigation, the pages inside it.
    ui.add("#", W("AdaptiveNav"))
    ui.x("designer.remove_widget", widget="home")
    ui.x("designer.remove_widget", widget="settings")
    for k, v in dict(
        title=q("Time & Invoices"), subtitle="root.business", logo='@image-url("images/app-icon.svg")',
        pages='["Dashboard", "Time", "Invoices", "Clients", "Settings"]',
        icons=f'[{I("layout-dashboard")}, {I("timer")}, {I("file-text")}, {I("users")}, {I("settings")}]',
        current="<=> root.page", sidebar_background=INK, sidebar_foreground="#cbd5e1",
        selected_background=ACCENT, selected_foreground="#ffffff", accent=ACCENT, sidebar_width="232px",
    ).items():
        ui.set("nav", k, v)
    ui.handler("nav", "page-changed(index)", Rust("page_changed"))

    # A running timer, on the Dashboard and Time pages.
    def timer_banner(id):
        return W("Rectangle", id, header="if root.timer_running", border_radius="14px", background=ACCENT)[
            W("HorizontalLayout", padding="14px", padding_left="18px", spacing="14px")[
                W("Image", source=I("clock"), colorize="#ffffff", width="20px", height="20px",
                  y="(parent.height - self.height) / 2"),
                W("VerticalLayout", alignment="center", horizontal_stretch="1", spacing="1px")[
                    W("Text", text=q("Tracking now"), font_size="11px", color="#c7d2fe", font_weight="600"),
                    W("Text", text="root.timer_label", font_size="14px", font_weight="600", color="#ffffff",
                      overflow="elide"),
                ],
                W("Text", text="root.timer_text", font_size="22px", font_weight="700", color="#ffffff",
                  vertical_alignment="center"),
                button(f"{id}_stop", q("Stop"), Rust("timer_toggle"), icon=I("square")),
            ]
        ]

    # Dashboard
    tiles = [
        ("t_week", "This week", "root.stat_week", "root.stat_week_note", "clock", ACCENT),
        ("t_unbilled", "Unbilled", "root.stat_unbilled", "root.stat_unbilled_note", "wallet", "#0891b2"),
        ("t_outstanding", "Outstanding", "root.stat_outstanding", "root.stat_outstanding_note", "receipt", "#d97706"),
        ("t_paid", "Paid", "root.stat_paid", "root.stat_paid_note", "circle-check", "#059669"),
    ]
    dashboard = page(0, "dash", "Dashboard", "root.today", actions=[
        button("dash_new_invoice", q("New invoice"), Rust("new_invoice"), primary=True, icon=I("plus"),
               y="(parent.height - self.height) / 2"),
    ], body=[
        timer_banner("dash_timer"),
        W("GridLayout", "tiles", spacing=f"{C} ? 10px : 16px")[
            *[W("StatTile", id, label=q(label), value=value, note=note, icon=I(icon), tint=tint,
                col=f"{C} ? {i % 2} : {i}", row=f"{C} ? {i // 2} : 0")
              for i, (id, label, value, note, icon, tint) in enumerate(tiles)],
        ],
        W("GridLayout", "dash_row", spacing=f"{C} ? 14px : 20px")[
            W("Card", "chart_card", title=q("Earnings"), subtitle="root.chart_note", col="0", row="0",
              colspan=f"{C} ? 2 : 1", horizontal_stretch="2")[
                W("BarChart", bars="root.bars", height="200px"),
            ],
            W("Card", "due_card", title=q("Waiting for payment"), action=q("All invoices"),
              col=f"{C} ? 0 : 1", row=f"{C} ? 1 : 0", colspan=f"{C} ? 2 : 1", horizontal_stretch="1",
              on={"action-clicked": "root.page = 2; root.page_changed(2);"})[
                W("InvoiceRow", header="for item in root.due_soon", item="item",
                  on={"clicked(id)": "root.page = 2; root.page_changed(2); root.invoice_clicked(id);"}),
                W("Text", header="if root.due_soon.length == 0", text=q("Nothing waiting: every invoice is paid."),
                  font_size="13px", color=MUTED, wrap="word-wrap"),
            ],
        ],
        W("Card", "recent_card", title=q("Recent time"), action=q("Timesheet"),
          on={"action-clicked": "root.page = 1; root.page_changed(1);"})[
            W("EntryRow", header="for e in root.recent", entry="e", compact=C,
              on={"clicked(id)": Rust("entry_clicked")}),
            W("Text", header="if root.recent.length == 0", text=q("No time yet. Start the timer on the Time page."),
              font_size="13px", color=MUTED),
        ],
    ])

    # Time
    time_page = page(1, "time", "Time", "root.week_label", actions=[
        button("add_entry", q("Add time"), Rust("new_entry"), icon=I("plus"), y="(parent.height - self.height) / 2"),
    ], body=[
        timer_banner("time_timer"),
        W("Card", "timer_card", header="if !root.timer_running", title=q("Timer"),
          subtitle=q("Pick the project, say what you're doing, start."))[
            W("FlexboxLayout", "timer_row", spacing="12px")[
                W("ComboBox", "timer_project_box", model="root.project_names", current_index="<=> root.timer_project",
                  min_width="240px"),
                W("LineEdit", "timer_note_edit", text="<=> root.timer_note", placeholder_text=q("What are you working on?"),
                  min_width="240px", horizontal_stretch="1"),
                button("start", q("Start timer"), Rust("timer_toggle"), primary=True, icon=I("play")),
            ],
        ],
        W("HorizontalLayout", "week_bar", spacing="8px")[
            button("prev_week_btn", q(""), Rust("prev_week"), icon=I("chevron-left"), width="40px"),
            button("this_week_btn", q("This week"), Rust("this_week")),
            button("next_week_btn", q(""), Rust("next_week"), icon=I("chevron-right"), width="40px"),
            W("Rectangle", horizontal_stretch="1"),
            W("Text", text='"Total  " + root.week_total', font_size="15px", font_weight="700", color=INK,
              vertical_alignment="center"),
        ],
        W("Card", "entries_card", pad=f"{C} ? 10px : 14px")[
            W("EntryRow", header="for e in root.entries", entry="e", compact=C,
              on={"clicked(id)": Rust("entry_clicked")}),
            W("Text", header="if root.entries.length == 0", text=q("No time this week. Start the timer, or Add time."),
              font_size="13px", color=MUTED, horizontal_alignment="center"),
        ],
    ])

    # Invoices: the list, and the picked one as it will print.
    paper = W("Card", "paper", pad=f"{C} ? 18px : 32px")[
        W("HorizontalLayout", "paper_head", spacing="12px")[
            W("VerticalLayout", spacing="4px", horizontal_stretch="1")[
                W("HorizontalLayout", header="if root.has_logo", alignment="start")[
                    W("Image", source="root.logo", height="40px", width="160px", image_fit="contain"),
                ],
                W("Text", text="root.inv.from_name", font_size="16px", font_weight="700", color=INK),
                W("Text", text="root.inv.from_address", font_size="12px", color=MUTED, wrap="word-wrap"),
            ],
            W("VerticalLayout", spacing="4px")[
                W("Text", text=q("INVOICE"), font_size="12px", font_weight="700", color=ACCENT,
                  horizontal_alignment="right", letter_spacing="1.5px"),
                W("Text", text="root.inv.number", font_size="18px", font_weight="700", color=INK,
                  horizontal_alignment="right"),
                W("HorizontalLayout", alignment="end")[
                    W("Pill", text="root.inv.status", tint="root.inv.tint"),
                ],
            ],
        ],
        W("GridLayout", "paper_meta", spacing="16px")[
            W("VerticalLayout", spacing="3px", col="0", row="0", colspan=f"{C} ? 2 : 1")[
                W("Text", text=q("BILL TO"), font_size="11px", font_weight="700", color=MUTED),
                W("Text", text="root.inv.client", font_size="14px", font_weight="600", color=INK),
                W("Text", text="root.inv.client_address", font_size="12px", color=MUTED, wrap="word-wrap"),
                W("Text", text="root.inv.client_email", font_size="12px", color=MUTED),
            ],
            W("VerticalLayout", spacing="3px", col=f"{C} ? 0 : 1", row=f"{C} ? 1 : 0")[
                W("Text", text=q("ISSUED"), font_size="11px", font_weight="700", color=MUTED),
                W("Text", text="root.inv.issued", font_size="13px", color=INK),
            ],
            W("VerticalLayout", spacing="3px", col=f"{C} ? 1 : 2", row=f"{C} ? 1 : 0")[
                W("Text", text=q("DUE"), font_size="11px", font_weight="700", color=MUTED),
                W("Text", text="root.inv.due", font_size="13px", color=INK),
            ],
        ],
        W("VerticalLayout", "paper_lines")[
            W("HorizontalLayout", padding_bottom="6px", spacing="12px")[
                W("Text", text=q("DESCRIPTION"), font_size="11px", font_weight="700", color=MUTED, horizontal_stretch="1"),
                W("Text", header=f"if !{C}", text=q("QTY"), font_size="11px", font_weight="700", color=MUTED,
                  width="56px", horizontal_alignment="right"),
                W("Text", header=f"if !{C}", text=q("RATE"), font_size="11px", font_weight="700", color=MUTED,
                  width="84px", horizontal_alignment="right"),
                W("Text", text=q("AMOUNT"), font_size="11px", font_weight="700", color=MUTED, width="96px",
                  horizontal_alignment="right"),
                W("Rectangle", header="if root.inv.editable", width="28px"),
            ],
            W("Rectangle", height="1px", background=INK),
            W("LineRow", header="for l in root.lines", line="l", editable="root.inv.editable", compact=C,
              on={"remove(id)": Rust("remove_line")}),
            W("HorizontalLayout", header="if root.inv.editable", padding_top="10px", alignment="start")[
                button("add_line_btn", q("Add a line"), Rust("add_line"), icon=I("plus")),
            ],
        ],
        W("HorizontalLayout", "paper_totals")[
            W("Rectangle", horizontal_stretch="1"),
            W("GridLayout", spacing_horizontal="24px", spacing_vertical="6px", min_width="240px")[
                W("Text", text=q("Subtotal"), font_size="13px", color=MUTED, row="0", col="0"),
                W("Text", text="root.inv.subtotal", font_size="13px", color=INK, row="0", col="1",
                  horizontal_alignment="right"),
                W("Text", text="root.inv.tax_label", font_size="13px", color=MUTED, row="1", col="0"),
                W("Text", text="root.inv.tax", font_size="13px", color=INK, row="1", col="1",
                  horizontal_alignment="right"),
                W("Text", text=q("Discount"), font_size="13px", color=MUTED, row="2", col="0"),
                W("Text", text='root.inv.discount == "" ? "–" : root.inv.discount', font_size="13px", color=INK,
                  row="2", col="1", horizontal_alignment="right"),
                W("Rectangle", height="1px", background=LINE, row="3", col="0", colspan="2"),
                W("Text", text=q("Total"), font_size="15px", font_weight="700", color=INK, row="4", col="0"),
                W("Text", text="root.inv.total", font_size="18px", font_weight="700", color=INK, row="4", col="1",
                  horizontal_alignment="right"),
            ],
        ],
        W("Text", header='if root.inv.paid_on != ""', text='"Paid on " + root.inv.paid_on', font_size="13px",
          font_weight="600", color="#059669"),
        W("Text", header='if root.inv.notes != ""', text="root.inv.notes", font_size="12px", color=MUTED,
          wrap="word-wrap"),
    ]

    invoices_page = page(2, "inv_page", "Invoices", "root.invoice_summary", actions=[
        button("new_invoice_btn", q("New invoice"), Rust("new_invoice"), primary=True, icon=I("plus"),
               y="(parent.height - self.height) / 2"),
    ], body=[
        W("HorizontalLayout", "inv_split", spacing="20px")[
            W("VerticalLayout", "inv_list", header=f"if !{C} || !root.inv_open", spacing="12px", alignment="start",
              max_width=f"{C} ? 100000px : 400px", min_width=f"{C} ? 0px : 320px")[
                W("HorizontalLayout", "filters", spacing="8px", alignment="start")[
                    W("Chip", header='for f[i] in ["All", "Drafts", "Unpaid", "Paid"]', text="f",
                      selected="root.invoice_filter == i",
                      on={"clicked": "root.invoice_filter = i; root.filter_changed(i);"}),
                ],
                W("Card", "inv_list_card", pad="8px")[
                    W("InvoiceRow", header="for item in root.invoices", item="item",
                      on={"clicked(id)": Rust("invoice_clicked")}),
                    W("Text", header="if root.invoices.length == 0", text=q("No invoices here yet."), font_size="13px",
                      color=MUTED, horizontal_alignment="center"),
                ],
            ],
            W("VerticalLayout", "inv_detail", header=f"if !{C} || root.inv_open", spacing="12px", alignment="start",
              horizontal_stretch="1")[
                W("HorizontalLayout", header=f"if {C}", alignment="start")[
                    button("inv_back", q("Invoices"), "root.inv_open = false;", icon=I("arrow-left")),
                ],
                W("Card", header="if root.inv_selected < 0", title=q("No invoice picked"),
                  subtitle=q("Pick one from the list, or make a New invoice from the time you've tracked.")),
                W("FlexboxLayout", "inv_actions", header="if root.inv_selected >= 0", spacing="8px")[
                    button("send_btn", q("Mark as sent"), Rust("mark_sent"), primary=True, icon=I("send"),
                           header='if root.inv.status == "Draft"'),
                    button("paid_btn", q("Mark as paid"), Rust("mark_paid"), primary=True, icon=I("check"),
                           header='if root.inv.status == "Sent" || root.inv.status == "Overdue"'),
                    button("pdf_btn", q("Save PDF"), Rust("export_pdf"), icon=I("download")),
                    button("print_btn", q("Print"), Rust("print_invoice"), icon=I("printer")),
                    button("email_btn", q("Email"), Rust("email_invoice"), icon=I("mail")),
                    button("edit_btn", q("Edit"), Rust("edit_invoice"), icon=I("pencil"),
                           header="if root.inv.editable"),
                    button("delete_inv_btn", q("Delete"), Rust("delete_invoice"), danger=True, icon=I("trash-2")),
                ],
                W("VerticalLayout", header="if root.inv_selected >= 0")[paper],
            ],
        ],
    ])

    # Clients
    def mini(label, value):
        return W("VerticalLayout", spacing="2px", horizontal_stretch="1")[
            W("Text", text=q(label), font_size="11px", font_weight="600", color=MUTED),
            W("Text", text=value, font_size="18px", font_weight="700", color=INK),
        ]

    detail_fields = [
        ("Name", line_edit("c_name_edit", "c_name", "Company or person")),
        ("Contact", line_edit("c_contact_edit", "c_contact", "Who invoices go to")),
        ("Email", line_edit("c_email_edit", "c_email", "accounts@…", input_type="text")),
        ("Currency", W("ComboBox", "c_currency_box", model="root.currencies", current_index="<=> root.c_currency")),
        ("Hourly rate", line_edit("c_rate_edit", "c_rate", "95")),
        ("Payment terms (days)", line_edit("c_terms_edit", "c_terms", "14")),
        ("Tax %", line_edit("c_tax_edit", "c_tax", "0")),
    ]
    clients_page = page(3, "cl_page", "Clients", "root.clients_note", actions=[
        button("new_client_btn", q("New client"), Rust("new_client"), primary=True, icon=I("plus"),
               y="(parent.height - self.height) / 2"),
    ], body=[
        W("HorizontalLayout", "cl_split", spacing="20px")[
            W("VerticalLayout", "cl_list", header=f"if !{C} || !root.client_open", alignment="start",
              max_width=f"{C} ? 100000px : 360px", min_width=f"{C} ? 0px : 300px")[
                W("Card", "cl_list_card", pad="8px")[
                    W("ClientRow", header="for item in root.clients", item="item",
                      on={"clicked(id)": Rust("client_clicked")}),
                    W("Text", header="if root.clients.length == 0", text=q("No clients yet: add your first."),
                      font_size="13px", color=MUTED, horizontal_alignment="center"),
                ],
            ],
            W("VerticalLayout", "cl_detail", header=f"if !{C} || root.client_open", spacing="14px", alignment="start",
              horizontal_stretch="1")[
                W("HorizontalLayout", header=f"if {C}", alignment="start")[
                    button("cl_back", q("Clients"), "root.client_open = false;", icon=I("arrow-left")),
                ],
                W("Card", "cl_stats", header="if root.client_selected > 0")[
                    W("HorizontalLayout", spacing="16px")[
                        mini("Hours this month", "root.c_hours"),
                        mini("Unbilled", "root.c_unbilled"),
                        mini("Outstanding", "root.c_outstanding"),
                    ],
                ],
                W("Card", "cl_form", title='root.client_selected > 0 ? "Details" : "New client"')[
                    W("GridLayout", "cl_grid", spacing="14px")[
                        *[field(label, child, col=f"{C} ? 0 : {i % 2}", row=f"{C} ? {i} : {i // 2}")
                          for i, (label, child) in enumerate(detail_fields)],
                        field("Address", W("TextEdit", "c_address_edit", text="<=> root.c_address", height="72px"),
                              col="0", row=f"{C} ? {len(detail_fields)} : {(len(detail_fields) + 1) // 2}",
                              colspan=f"{C} ? 1 : 2"),
                    ],
                    W("HorizontalLayout", spacing="8px", alignment="end")[
                        button("delete_client_btn", q("Delete"), Rust("delete_client"), danger=True, icon=I("trash-2"),
                               header="if root.client_selected > 0"),
                        button("save_client_btn", q("Save"), Rust("save_client"), primary=True, icon=I("check")),
                    ],
                ],
                W("Card", "cl_projects", header="if root.client_selected > 0", title=q("Projects"),
                  action=q("Add project"), pad="12px", on={"action-clicked": Rust("new_project")})[
                    W("ClientRow", header="for item in root.client_projects", item="item",
                      on={"clicked(id)": Rust("project_clicked")}),
                    W("Text", header="if root.client_projects.length == 0",
                      text=q("No projects yet. Time is tracked against a project."), font_size="13px", color=MUTED),
                ],
            ],
        ],
    ])

    # Settings
    sfields = [
        ("Business name", line_edit("s_name_edit", "s_name", "Your name or company")),
        ("Email", line_edit("s_email_edit", "s_email", "you@…")),
        ("Phone", line_edit("s_phone_edit", "s_phone", "")),
        ("Tax or VAT number", line_edit("s_tax_id_edit", "s_tax_id", "")),
    ]
    ifields = [
        ("Number prefix", line_edit("s_prefix_edit", "s_prefix", "INV-")),
        ("Next number", line_edit("s_next_edit", "s_next", "1")),
        ("Payment terms (days)", line_edit("s_terms_edit", "s_terms", "14")),
        ("Default tax %", line_edit("s_tax_edit", "s_tax", "0")),
        ("Default hourly rate", line_edit("s_rate_edit", "s_rate", "90")),
        ("Weekly goal (hours)", line_edit("s_goal_edit", "s_goal", "32")),
        ("Currency", W("ComboBox", "s_currency_box", model="root.currencies", current_index="<=> root.s_currency")),
    ]

    def grid(id, items, cols=2):
        return W("GridLayout", id, spacing="14px")[
            *[field(label, child, col=f"{C} ? 0 : {i % cols}", row=f"{C} ? {i} : {i // cols}")
              for i, (label, child) in enumerate(items)]
        ]

    settings_page = page(4, "set_page", "Settings", q("Your business, invoices and data"), actions=[
        button("save_settings_btn", q("Save"), Rust("save_settings"), primary=True, icon=I("check"),
               y="(parent.height - self.height) / 2"),
    ], body=[
        W("Card", "biz_card", title=q("Your business"), subtitle=q("On every invoice"))[
            W("HorizontalLayout", spacing="14px", alignment="start")[
                W("Rectangle", "logo_box", width="64px", height="64px", border_radius="12px", background="#f1f5f9",
                  border_width="1px", border_color=LINE)[
                    W("Image", header="if root.has_logo", source="root.logo", width="52px", height="52px",
                      image_fit="contain", x="6px", y="6px"),
                    W("Image", header="if !root.has_logo", source=I("image"), colorize="#94a3b8", width="24px",
                      height="24px", x="20px", y="20px"),
                ],
                W("VerticalLayout", alignment="center", spacing="6px")[
                    W("HorizontalLayout", spacing="8px")[
                        button("logo_btn", q("Choose logo"), Rust("choose_logo")),
                        button("logo_remove_btn", q("Remove"), Rust("remove_logo"), header="if root.has_logo"),
                    ],
                    W("Text", text=q("PNG or JPEG, shown at the top of invoices"), font_size="12px", color=MUTED),
                ],
            ],
            grid("biz_grid", sfields),
            field("Address", W("TextEdit", "s_address_edit", text="<=> root.s_address", height="72px")),
            field("Payment details (bank, PayPal…)", W("TextEdit", "s_payment_edit", text="<=> root.s_payment",
                                                         height="72px")),
        ],
        W("Card", "inv_set_card", title=q("Invoices and time"))[grid("inv_grid", ifields)],
        W("Card", "data_card", title=q("Your data"), subtitle=q("Kept on this device, in a SQLite database"))[
            W("FlexboxLayout", spacing="8px")[
                button("export_btn", q("Export CSV"), Rust("export_csv"), icon=I("download")),
                button("backup_btn", q("Back up database"), Rust("backup"), icon=I("database")),
                button("sample_btn", q("Load sample data"), Rust("load_sample"), icon=I("briefcase")),
                button("delete_all_btn", 'root.delete_armed ? "Press again to delete everything" : "Delete all data"',
                       Rust("delete_all"), danger=True, icon=I("trash-2")),
            ],
        ],
    ])

    for p in [dashboard, time_page, invoices_page, clients_page, settings_page]:
        ui.add("nav", p)

    # The sheet: a scrim and a panel (centred; from the bottom on a phone).
    def sheet_part(kind, *children):
        return W("VerticalLayout", f"sheet_{kind}", header=f'if root.sheet == "{kind}"', spacing="12px")[children]

    sheet = W("Rectangle", "scrim", header='if root.sheet != ""', background="#0f172a80")[
        W("TouchArea", "scrim_area", on={"clicked": 'root.sheet = ""; root.sheet_error = "";'}),
        W("Rectangle", "panel", background="#ffffff", border_radius="16px",
          width="min(520px, parent.width - 24px)", height="self.preferred-height",
          x="(parent.width - self.width) / 2",
          y=f"{C} ? parent.height - self.height - 12px - root.safe-area-insets.bottom : (parent.height - self.height) / 2")[
            W("TouchArea"),
            W("VerticalLayout", "panel_col", padding="22px", spacing="14px")[
                W("HorizontalLayout", spacing="8px")[
                    W("Text", text="root.sheet_title", font_size="18px", font_weight="700", color=INK,
                      horizontal_stretch="1", vertical_alignment="center"),
                    button("sheet_close", q(""), 'root.sheet = ""; root.sheet_error = "";', icon=I("x"), width="36px"),
                ],
                W("Text", header='if root.sheet_error != ""', text="root.sheet_error", color=DANGER, font_size="13px",
                  wrap="word-wrap"),
                sheet_part("entry",
                    field("Project", W("ComboBox", "e_project_box", model="root.project_names",
                                       current_index="<=> root.e_project")),
                    W("HorizontalLayout", spacing="12px")[
                        field("Date", W("HorizontalLayout", spacing="6px")[
                            line_edit("e_date_edit", "e_date", "2026-12-08"),
                            button("e_date_btn", q(""), 'root.date_target = "entry"; picker.show();',
                                   icon=I("clock"), width="40px"),
                        ], horizontal_stretch="2"),
                        field("Hours (1:30 or 1.5)", line_edit("e_hours_edit", "e_hours", "1:30"),
                              horizontal_stretch="1"),
                    ],
                    field("Description", line_edit("e_note_edit", "e_note", "What you did")),
                    W("CheckBox", "e_billable_box", text=q("Billable"), checked="<=> root.e_billable"),
                    W("HorizontalLayout", spacing="8px", alignment="end")[
                        button("e_delete", q("Delete"), Rust("delete_entry"), danger=True, icon=I("trash-2"),
                               header="if root.e_existing"),
                        button("e_save", q("Save"), Rust("save_entry"), primary=True, icon=I("check")),
                    ],
                ),
                sheet_part("project",
                    field("Project name", line_edit("p_name_edit", "p_name", "Website redesign")),
                    W("HorizontalLayout", spacing="12px")[
                        field("Hourly rate (empty: the client's)", line_edit("p_rate_edit", "p_rate", "")),
                        field("Budget (hours)", line_edit("p_budget_edit", "p_budget", "")),
                    ],
                    W("HorizontalLayout", spacing="8px", alignment="end")[
                        button("p_archive", q("Archive"), Rust("archive_project"), header="if root.p_existing"),
                        button("p_save", q("Save"), Rust("save_project"), primary=True, icon=I("check")),
                    ],
                ),
                sheet_part("invoice",
                    field("Client", W("ComboBox", "n_client_box", model="root.client_names",
                                      current_index="<=> root.n_client",
                                      on={"selected(value)": Rust("invoice_client_changed")})),
                    W("HorizontalLayout", spacing="12px")[
                        field("Time from", line_edit("n_from_edit", "n_from", "2026-11-01",
                                                     on={"edited(text)": Rust("invoice_client_changed")})),
                        field("to", line_edit("n_to_edit", "n_to", "2026-11-30",
                                              on={"edited(text)": Rust("invoice_client_changed")})),
                    ],
                    W("Rectangle", border_radius="10px", background="#f1f5f9")[
                        W("VerticalLayout", padding="12px")[
                            W("Text", text="root.n_preview", font_size="13px", color=INK, wrap="word-wrap"),
                        ],
                    ],
                    W("HorizontalLayout", spacing="8px", alignment="end")[
                        button("n_create", q("Create draft"), Rust("create_invoice"), primary=True, icon=I("file-text")),
                    ],
                ),
                sheet_part("line",
                    field("Description", line_edit("l_desc_edit", "l_desc", "Design work")),
                    W("HorizontalLayout", spacing="12px")[
                        field("Quantity", line_edit("l_qty_edit", "l_qty", "1")),
                        field("Price", line_edit("l_rate_edit", "l_rate", "0.00")),
                    ],
                    W("HorizontalLayout", spacing="8px", alignment="end")[
                        button("l_save", q("Add line"), Rust("save_line"), primary=True, icon=I("plus")),
                    ],
                ),
                sheet_part("details",
                    W("HorizontalLayout", spacing="12px")[
                        field("Issued", line_edit("d_issued_edit", "d_issued", "2026-12-08")),
                        field("Due", line_edit("d_due_edit", "d_due", "2026-12-22")),
                    ],
                    W("HorizontalLayout", spacing="12px")[
                        field("Tax %", line_edit("d_tax_edit", "d_tax", "0")),
                        field("Discount", line_edit("d_discount_edit", "d_discount", "0.00")),
                    ],
                    field("Notes", W("TextEdit", "d_notes_edit", text="<=> root.d_notes", height="72px")),
                    W("HorizontalLayout", spacing="8px", alignment="end")[
                        button("d_save", q("Save"), Rust("save_invoice"), primary=True, icon=I("check")),
                    ],
                ),
            ],
        ],
    ]
    ui.add("#", sheet)

    # The toast.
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
