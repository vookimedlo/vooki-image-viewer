//! Panel nástrojů.

use futures_util::future::{join, join_all};
use winio::prelude::*;

use vooki_core::action::Action;

use crate::platform;

const BUTTONS: &[&[Action]] = &[
    &[Action::OpenFile, Action::OpenFolder],
    &[Action::Previous, Action::Next],
    &[
        Action::RotateLeft,
        Action::RotateRight,
        Action::FlipHorizontally,
        Action::FlipVertically,
    ],
    &[Action::ZoomOut, Action::ZoomIn, Action::ZoomReset],
];

pub struct AppToolBar {
    buttons: Vec<(Action, Child<ToolBarButton>)>,
    fit: Child<ToolBarCheckBox>,
    fullscreen: Child<ToolBarButton>,
    _separators: Vec<Child<ToolBarSeparator>>,
    bar: Child<ToolBar>,
}

impl AppToolBar {
    pub fn set_visible(&mut self, visible: bool) -> Result<()> {
        self.bar.set_visible(visible)
    }

    pub fn set_fit(&mut self, fit: bool) -> Result<()> {
        if self.fit.is_checked()? != fit {
            self.fit.set_checked(fit)?;
        }
        Ok(())
    }

    pub fn set_has_image(&mut self, has_image: bool) -> Result<()> {
        for (a, button) in &mut self.buttons {
            if a.needs_image() {
                button.set_enabled(has_image)?;
            }
        }
        Ok(())
    }
}

impl Component for AppToolBar {
    type Error = Error;
    type Event = Action;
    type Init<'a> = BorrowedWindow<'a>;
    type Message = Action;

    async fn init(window: Self::Init<'_>, _sender: &ComponentSender<Self>) -> Result<Self> {
        let bar = Child::<ToolBar>::init(window).await?;
        let (mut buttons, mut separators) = (Vec::new(), Vec::new());
        for group in BUTTONS {
            for action in *group {
                let mut button = Child::<ToolBarButton>::init(&*bar).await?;
                platform::decorate_tool_button(&mut button, *action)?;
                buttons.push((*action, button));
            }
            separators.push(Child::<ToolBarSeparator>::init(&*bar).await?);
        }
        let mut fit = Child::<ToolBarCheckBox>::init(&*bar).await?;
        platform::decorate_tool_check(&mut fit, Action::FitToWindow)?;
        let mut fullscreen = Child::<ToolBarButton>::init(&*bar).await?;
        platform::decorate_tool_button(&mut fullscreen, Action::Fullscreen)?;
        Ok(Self {
            buttons,
            fit,
            fullscreen,
            _separators: separators,
            bar,
        })
    }

    async fn start(&mut self, sender: &ComponentSender<Self>) -> ! {
        let buttons = self.buttons.iter_mut().map(|(action, button)| async {
            let action = *action;
            button
                .start(sender, move |e| {
                    matches!(e, ToolBarButtonEvent::Click).then_some(action)
                })
                .await;
        });
        let fit = async {
            self.fit
                .start(sender, |e| {
                    matches!(e, ToolBarCheckBoxEvent::Click).then_some(Action::FitToWindow)
                })
                .await;
        };
        let fullscreen = async {
            self.fullscreen
                .start(sender, |e| {
                    matches!(e, ToolBarButtonEvent::Click).then_some(Action::Fullscreen)
                })
                .await;
        };
        join(join_all(buttons), join(fit, fullscreen)).await;
        std::future::pending().await
    }

    async fn update_children(&mut self) -> Result<bool> {
        for (_, button) in &mut self.buttons {
            button.update().await?;
        }
        self.fit.update().await?;
        self.fullscreen.update().await?;
        Ok(false)
    }

    async fn update(&mut self, action: Action, sender: &ComponentSender<Self>) -> Result<bool> {
        sender.output(action);
        Ok(false)
    }
}
