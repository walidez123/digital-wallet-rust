use laravel::mail::{Mailable, Message};

pub struct EmailVerificationCodeMail {
    pub name: String,
    pub code: String,
    pub expires_minutes: i64,
}

impl Mailable for EmailVerificationCodeMail {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new().subject("Verify your email address").text(format!(
            "Hello {},\n\nYour email verification code is: {}\nThis code expires in {} minutes.",
            self.name, self.code, self.expires_minutes
        )))
    }
}

pub struct PasswordResetCodeMail {
    pub name: String,
    pub token: String,
    pub expires_minutes: i64,
}

impl Mailable for PasswordResetCodeMail {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new().subject("Reset your password").text(format!(
            "Hello {},\n\nUse this token to reset your password: {}\nThis token expires in {} minutes.",
            self.name, self.token, self.expires_minutes
        )))
    }
}
