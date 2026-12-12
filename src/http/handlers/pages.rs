use laravel::inertia::{self, Page};

pub async fn dashboard() -> Page {
    inertia::render("Dashboard", ())
}

pub async fn login() -> Page {
    inertia::render("Auth/Login", ())
}

pub async fn register() -> Page {
    inertia::render("Auth/Register", ())
}

pub async fn verify() -> Page {
    inertia::render("Auth/VerifyEmail", ())
}

pub async fn reset_password() -> Page {
    inertia::render("Auth/ResetPassword", ())
}

pub async fn savings() -> Page {
    inertia::render("Savings", ())
}

pub async fn social() -> Page {
    inertia::render("Social", ())
}

pub async fn support() -> Page {
    inertia::render("Support", ())
}

pub async fn notifications() -> Page {
    inertia::render("Notifications", ())
}

pub async fn profile() -> Page {
    inertia::render("Profile", ())
}

pub async fn admin() -> Page {
    inertia::render("Admin", ())
}
