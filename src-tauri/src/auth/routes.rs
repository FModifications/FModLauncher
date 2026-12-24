pub enum Endpoint {
    Status,
    Build,
    Login,
    LoginExchange,
    Account,
    Shop,
    Quests,
    Leaderboard,
    ArenaLeaderboard,
    Friends,
    Presence,
    News,
    Servers,
    Updates,
    Exchange,
    Store,
    StoreCheckout,
    PurchaseExternal,
}

impl Endpoint {
    pub fn path(self) -> &'static str {
        match self {
            Self::Build => "/launcher/build",
            Self::Status => "/launcher/status",
            Self::Login => "/launcher/login",
            Self::LoginExchange => "/launcher/login/exchange",
            Self::Account => "/launcher/me",
            Self::Shop => "/launcher/shop",
            Self::Quests => "/launcher/quests",
            Self::Leaderboard => "/launcher/leaderboard",
            Self::ArenaLeaderboard => "/launcher/leaderboard/arena",
            Self::Friends => "/launcher/friends",
            Self::Presence => "/launcher/online",
            Self::News => "/launcher/news",
            Self::Servers => "/launcher/servers",
            Self::Updates => "/launcher/updates",
            Self::Exchange => "/launcher/exchange",
            Self::Store => "/launcher/store",
            Self::StoreCheckout => "/launcher/store/checkout",
            Self::PurchaseExternal => "/purchase/external",
        }
    }
}
