//! Переписка по заявкам (Phase 41.5): правила доступа и чистые помощники.
//!
//! Без I/O. Статус проверяет сервер (D-07); длину текста - `domain::im`.

use crate::auth::Role;
use crate::domain::repairs::OPEN_REPAIR_STATUSES;

/// Писать можно только пока заявка открыта (D-07).
pub fn can_post_status(status: &str) -> bool {
    OPEN_REPAIR_STATUSES.contains(&status)
}

/// Чат есть у всех типов заявок, кроме регистрации в AD (D-05).
pub fn request_type_has_chat(request_type: &str) -> bool {
    matches!(request_type, "repair" | "cartridge_replace" | "free_form")
}

/// Единое правило доступа к переписке заявки (D-01): Администратор и Менеджер - всегда;
/// сотрудник - только как автор заявки или её участник. Без `user_id` сотруднику отказ.
///
/// Активность и удалённость учётной записи здесь не проверяются - это делает вызывающий слой.
pub fn request_chat_can_access(
    role: &Role,
    user_id: Option<i64>,
    requested_by: Option<i64>,
    participants: &[i64],
) -> bool {
    match role {
        Role::Admin | Role::Manager => true,
        Role::Employee => {
            user_id.is_some_and(|uid| requested_by == Some(uid) || participants.contains(&uid))
        }
    }
}

/// Текст без ведущих и замыкающих пробелов.
pub fn normalize_text(raw: &str) -> String {
    raw.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn post_status() {
        for s in ["open", "in_progress", "in_repair"] {
            assert!(can_post_status(s), "{s}");
        }
        for s in ["completed", "rejected", "cancelled", "junk", ""] {
            assert!(!can_post_status(s), "{s}");
        }
    }

    #[test]
    fn chat_types() {
        for t in ["repair", "cartridge_replace", "free_form"] {
            assert!(request_type_has_chat(t));
        }
        assert!(!request_type_has_chat("ad_register"));
    }

    #[test]
    fn text_helpers() {
        assert_eq!(normalize_text("  привет \n"), "привет");
    }

    #[test]
    fn request_chat_access_truth_table() {
        const ME: i64 = 7;
        const OTHER: i64 = 8;
        for role in [Role::Admin, Role::Manager, Role::Employee] {
            for user_id in [Some(ME), None] {
                for requested_by in [Some(ME), Some(OTHER), None] {
                    for participants in [&[][..], &[OTHER][..], &[OTHER, ME][..]] {
                        let own = user_id.is_some()
                            && (requested_by == user_id || participants.contains(&ME));
                        let expected = match role {
                            Role::Admin | Role::Manager => true,
                            Role::Employee => own,
                        };
                        assert_eq!(
                            request_chat_can_access(&role, user_id, requested_by, participants),
                            expected,
                            "{role:?} {user_id:?} {requested_by:?} {participants:?}"
                        );
                    }
                }
            }
        }
    }

    /// D-03: правила «нет чата» и «закрытая заявка» остаются отдельными от правила доступа.
    #[test]
    fn request_chat_other_rules_unchanged() {
        assert!(!request_type_has_chat("ad_register"));
        assert!(!can_post_status("completed"));
    }
}
