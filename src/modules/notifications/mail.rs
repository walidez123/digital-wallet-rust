use laravel::mail::{Mailable, Message};

pub struct NotificationAlertMail {
    pub name: String,
    pub title: String,
    pub body: String,
}

impl Mailable for NotificationAlertMail {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new()
            .subject(&self.title)
            .text(format!("Hello {},\n\n{}\n\n{}", self.name, self.title, self.body)))
    }
}
