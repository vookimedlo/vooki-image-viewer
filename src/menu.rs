//! Hlavní menu.

use futures_util::future::{join, join_all};
use winio::prelude::*;

use vooki_core::action::Action;

use crate::platform;

enum Entry {
    Item(Action),
    Check(Action),
    Separator,
}

use Action::*;
use Entry::{Check, Item, Separator};

const MENU: &[(&str, &[Entry])] = &[
    (
        "Soubor",
        &[Item(OpenFile), Item(OpenFolder), Separator, Item(Quit)],
    ),
    (
        "Obrázek",
        &[
            Item(Previous),
            Item(Next),
            Separator,
            Item(RotateLeft),
            Item(RotateRight),
            Item(FlipHorizontally),
            Item(FlipVertically),
            Separator,
            Item(ZoomIn),
            Item(ZoomOut),
            Item(ZoomReset),
            Check(FitToWindow),
            Separator,
            Item(ScrollUp),
            Item(ScrollDown),
            Item(ScrollLeft),
            Item(ScrollRight),
        ],
    ),
    (
        "Zobrazení",
        &[
            Item(Fullscreen),
            Separator,
            Check(ToggleToolBar),
            Check(ToggleNavigation),
            Check(ToggleStatusBar),
        ],
    ),
    ("Nápověda", &[Item(About)]),
];

pub struct AppMenu {
    // Položky se musí uvolnit dřív než menu, ve kterém jsou.
    items: Vec<(Action, Child<MenuItem>)>,
    checks: Vec<(Action, Child<CheckMenuItem>)>,
    _separators: Vec<Child<SeparatorMenuItem>>,
    _menus: Vec<Child<MenuBarItem>>,
    bar: Child<MenuBar>,
}

impl AppMenu {
    pub fn set_visible(&mut self, visible: bool) -> Result<()> {
        self.bar.set_visible(visible)
    }

    pub fn set_checked(&mut self, action: Action, checked: bool) -> Result<()> {
        for (a, item) in &mut self.checks {
            if *a == action && item.is_checked()? != checked {
                item.set_checked(checked)?;
            }
        }
        Ok(())
    }

    pub fn set_has_image(&mut self, has_image: bool) -> Result<()> {
        for (a, item) in &mut self.items {
            if a.needs_image() {
                item.set_enabled(has_image)?;
            }
        }
        Ok(())
    }
}

impl Component for AppMenu {
    type Error = Error;
    type Event = Action;
    type Init<'a> = BorrowedWindow<'a>;
    type Message = Action;

    async fn init(window: Self::Init<'_>, _sender: &ComponentSender<Self>) -> Result<Self> {
        let bar = Child::<MenuBar>::init(window).await?;
        let (mut menus, mut items) = (Vec::new(), Vec::new());
        let (mut checks, mut separators) = (Vec::new(), Vec::new());
        for (title, entries) in MENU {
            let mut menu = Child::<MenuBarItem>::init(&*bar).await?;
            menu.set_text(title)?;
            for entry in *entries {
                match entry {
                    Item(action) => {
                        let mut item = Child::<MenuItem>::init(&menu).await?;
                        item.set_text(action.label())?;
                        platform::decorate_menu_item(&*item, *action)?;
                        items.push((*action, item));
                    }
                    Check(action) => {
                        let mut item = Child::<CheckMenuItem>::init(&menu).await?;
                        item.set_text(action.label())?;
                        platform::decorate_menu_item(&*item, *action)?;
                        checks.push((*action, item));
                    }
                    Separator => {
                        separators.push(Child::<SeparatorMenuItem>::init(&menu).await?);
                    }
                }
            }
            menus.push(menu);
        }
        Ok(Self {
            items,
            checks,
            _separators: separators,
            _menus: menus,
            bar,
        })
    }

    async fn start(&mut self, sender: &ComponentSender<Self>) -> ! {
        let items = self.items.iter_mut().map(|(action, item)| async {
            let action = *action;
            item.start(sender, move |e| {
                matches!(e, MenuItemEvent::Click).then_some(action)
            })
            .await;
        });
        let checks = self.checks.iter_mut().map(|(action, item)| async {
            let action = *action;
            item.start(sender, move |e| {
                matches!(e, CheckMenuItemEvent::Click).then_some(action)
            })
            .await;
        });
        join(join_all(items), join_all(checks)).await;
        std::future::pending().await
    }

    async fn update_children(&mut self) -> Result<bool> {
        for (_, item) in &mut self.items {
            item.update().await?;
        }
        for (_, item) in &mut self.checks {
            item.update().await?;
        }
        Ok(false)
    }

    async fn update(&mut self, action: Action, sender: &ComponentSender<Self>) -> Result<bool> {
        sender.output(action);
        Ok(false)
    }
}
