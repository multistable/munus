// SPDX-License-Identifier: Apache-2.0
//! The operations of A2A, one sum for both of its HTTP bindings, and the name JSON-RPC calls each by.

use a2a::methods;

/// An operation of A2A (§9.4, §11.3), by whichever binding it comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operation {
    /// Reads a task.
    GetTask,
    /// Sends a message.
    SendMessage,
    /// Sends a message, its answer a stream.
    SendStreamingMessage,
    /// Lists tasks.
    ListTasks,
    /// Cancels a task.
    CancelTask,
    /// Follows a task, as a stream.
    SubscribeToTask,
    /// Reads the extended card.
    GetExtendedAgentCard,
    /// Any of the four on a task's push notifications.
    PushNotifications,
}

impl Operation {
    /// Every operation, by the name JSON-RPC calls it, the four on push notifications each.
    pub(crate) const METHODS: [(&'static str, Self); 11] = [
        (methods::GET_TASK, Self::GetTask),
        (methods::SEND_MESSAGE, Self::SendMessage),
        (methods::SEND_STREAMING_MESSAGE, Self::SendStreamingMessage),
        (methods::LIST_TASKS, Self::ListTasks),
        (methods::CANCEL_TASK, Self::CancelTask),
        (methods::SUBSCRIBE_TO_TASK, Self::SubscribeToTask),
        (methods::GET_EXTENDED_AGENT_CARD, Self::GetExtendedAgentCard),
        (methods::CREATE_PUSH_CONFIG, Self::PushNotifications),
        (methods::GET_PUSH_CONFIG, Self::PushNotifications),
        (methods::LIST_PUSH_CONFIGS, Self::PushNotifications),
        (methods::DELETE_PUSH_CONFIG, Self::PushNotifications),
    ];

    /// Returns whether its answer is a stream of events (§3.1.2, §3.1.6).
    pub(crate) const fn streams(self) -> bool {
        match self {
            Self::SendStreamingMessage | Self::SubscribeToTask => true,
            Self::GetTask
            | Self::SendMessage
            | Self::ListTasks
            | Self::CancelTask
            | Self::GetExtendedAgentCard
            | Self::PushNotifications => false,
        }
    }

    /// Returns whether munus serves it; one it does not is refused as [`Refused::Unserved`] says
    /// (`Serving::operated`), and the page's table of operations says which, from here.
    ///
    /// [`Refused::Unserved`]: crate::refused::Refused::Unserved
    pub(crate) const fn served(self) -> bool {
        match self {
            Self::GetTask
            | Self::SendMessage
            | Self::SendStreamingMessage
            | Self::ListTasks
            | Self::CancelTask
            | Self::SubscribeToTask => true,
            Self::GetExtendedAgentCard | Self::PushNotifications => false,
        }
    }

    /// Returns the operation JSON-RPC calls `method`; none where it calls none so.
    pub(crate) fn called(method: &str) -> Option<Self> {
        (Self::METHODS.iter())
            .find(|(name, _)| *name == method)
            .map(|(_, operation)| *operation)
    }
}
