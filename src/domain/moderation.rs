#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModerationOutcome {
    Approved,
    FlaggedNsfw { reason: String },
}

const NSFW_EXACT_WORDS: &[&str] = &[
    "porn",
    "porno",
    "pornography",
    "xxx",
    "nsfw",
    "nude",
    "nudes",
    "naked",
    "hentai",
    "onlyfans",
    "sex",
    "sexy",
    "boobs",
    "tits",
    "pussy",
    "cock",
    "dick",
    "penis",
    "vagina",
    "blowjob",
    "handjob",
    "anal",
    "cumshot",
    "fetish",
    "escort",
    "camgirl",
    "stripper",
    "fuck",
    "fucking",
    "motherfucker",
    "bitch",
    "whore",
    "slut",
    "cunt",
    "bastard",
    "asshole",
    "shithead",
];

const SPAM_DOMAINS: &[&str] = &["http://", "https://", "t.me/", "bit.ly/", "tinyurl.com/"];

fn normalize_for_moderation(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let lower = ch.to_ascii_lowercase();
        let mapped = match lower {
            '0' => 'o',
            '1' | '!' | '|' => 'i',
            '3' => 'e',
            '4' | '@' => 'a',
            '5' | '$' => 's',
            '7' => 't',
            '_' | '.' | '-' => ' ',
            '*' => '*',
            c if c.is_ascii_alphanumeric() || c.is_whitespace() => c,
            _ => continue,
        };
        out.push(mapped);
    }
    out
}

fn matches_wildcard_banned(token: &str, banned: &str) -> bool {
    if !token.contains('*') || token.len() != banned.len() {
        return false;
    }
    let literal_count = token.bytes().filter(|&b| b != b'*').count();
    literal_count >= 2
        && token
            .bytes()
            .zip(banned.bytes())
            .all(|(t, b)| t == b'*' || t == b)
}

pub fn moderate_review_text(title: &str, comment: &str) -> ModerationOutcome {
    let combined_raw = format!("{} {}", title, comment).to_lowercase();
    for spam in SPAM_DOMAINS {
        if combined_raw.contains(spam) {
            return ModerationOutcome::FlaggedNsfw {
                reason: "External links are held for moderation".to_string(),
            };
        }
    }

    let normalized = normalize_for_moderation(&combined_raw);
    let raw_tokens: Vec<&str> = normalized.split_whitespace().collect();
    let stripped = normalized.replace('*', " ");
    let words: Vec<&str> = stripped.split_whitespace().collect();
    let collapsed: String = words.join("");

    for banned in NSFW_EXACT_WORDS {
        if words.contains(banned)
            || raw_tokens
                .iter()
                .any(|token| matches_wildcard_banned(token, banned))
        {
            return ModerationOutcome::FlaggedNsfw {
                reason: "Flagged by automated NSFW & profanity filter".to_string(),
            };
        }
        if banned.len() >= 4 && collapsed.contains(banned) {
            return ModerationOutcome::FlaggedNsfw {
                reason: "Flagged by automated NSFW obfuscation filter".to_string(),
            };
        }
    }

    ModerationOutcome::Approved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_clean_food_review() {
        assert_eq!(
            moderate_review_text(
                "Crispy biryani & fast delivery",
                "The chicken bowl arrived piping hot in Horamavu. Great portion!"
            ),
            ModerationOutcome::Approved
        );
    }

    #[test]
    fn flags_nsfw_and_leet_obfuscation() {
        assert!(matches!(
            moderate_review_text("Bad", "Check my p0rn link"),
            ModerationOutcome::FlaggedNsfw { .. }
        ));
        assert!(matches!(
            moderate_review_text("Review", "What the f*ck is this"),
            ModerationOutcome::FlaggedNsfw { .. }
        ));
        assert!(matches!(
            moderate_review_text("NSFW", "send nudes"),
            ModerationOutcome::FlaggedNsfw { .. }
        ));
    }
}
