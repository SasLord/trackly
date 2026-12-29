//! Golden-сверка DTO слоя видимости (Фаза 50-03): сериализация Rust совпадает с
//! общей фикстурой, которую читает и JS-зеркало. Имена вымышленные.

use serde_json::Value;

use trackly_app::dto::im::{
    ImConversationDto, ImForwardedFromDto, ImInfoReaderDto, ImLastMessageDto,
    ImMessageAttachmentDto, ImMessageDto, ImMessageInfoDto, ImPinnedMessageDto, ImReactionDto,
    ImReplyToDto,
};

const FIXTURE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../ui/scripts/fixtures/chat-messages/dto-visibility.json"
));

const EMPTY_DOC: &str = r#"{"v":1,"doc":{"type":"doc","content":[]}}"#;

fn doc(t: &str) -> String {
    format!(
        r#"{{"v":1,"doc":{{"type":"doc","content":[{{"type":"paragraph","content":[{{"type":"text","text":"{t}"}}]}}]}}}}"#
    )
}

fn base(id: i64, seq: i64, rev: i64, text: &str) -> ImMessageDto {
    ImMessageDto {
        id,
        conversation_id: 7,
        seq,
        rev,
        kind: "text".into(),
        author_user_id: Some(1),
        client_msg_id: None,
        is_own: false,
        body_json: doc(text),
        body_text: text.into(),
        created_at_utc: 1_700_000_000,
        reply_to_id: None,
        author_full_name: Some("Иванов И.И.".into()),
        reply_to: None,
        attachments: vec![],
        edited_at_utc: None,
        deleted: false,
        purged: false,
        reactions: vec![],
        forwarded_from: None,
        attention: None,
        attention_rev: None,
        mention_unseen: false,
        moved_from_request_id: None,
        read_by_other: false,
    }
}

fn deleted_reply() -> ImReplyToDto {
    ImReplyToDto {
        id: 3,
        seq: 3,
        available: false,
        author_full_name: None,
        preview: None,
        deleted: true,
    }
}

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).expect("фикстура - корректный JSON")
}

#[test]
fn messages_serialize_as_fixture() {
    let mut edited = base(2, 2, 5, "Исправлено");
    edited.edited_at_utc = Some(1_700_000_100);
    edited.client_msg_id = Some("c-0002".into());
    edited.is_own = true;
    edited.author_user_id = Some(2);
    edited.author_full_name = Some("Петров П.П.".into());
    let mut deleted = base(3, 3, 6, "");
    deleted.body_json = EMPTY_DOC.into();
    deleted.deleted = true;
    let mut forwarded = base(4, 4, 4, "Из другой беседы");
    forwarded.forwarded_from = Some(ImForwardedFromDto {
        author_user_id: Some(3),
        author_name: "Сидоров С.С.".into(),
    });
    let mut rich = base(5, 5, 8, "С реакциями");
    rich.attachments = vec![ImMessageAttachmentDto {
        id: 11,
        name: "схема.png".into(),
        mime: "image/png".into(),
        size: 2048,
        has_thumb: true,
        deleted: false,
    }];
    rich.reactions = vec![
        ImReactionDto {
            emoji: "👍".into(),
            count: 2,
            mine: true,
        },
        ImReactionDto {
            emoji: "🎉".into(),
            count: 1,
            mine: false,
        },
    ];
    rich.reply_to_id = Some(3);
    rich.reply_to = Some(deleted_reply());
    // Надгробие стирания навсегда (Фаза 52): автора и текста нет, deleted и purged.
    let mut purged = base(6, 6, 9, "");
    purged.body_json = EMPTY_DOC.into();
    purged.author_user_id = None;
    purged.author_full_name = None;
    purged.deleted = true;
    purged.purged = true;
    let got = serde_json::to_value(vec![
        base(1, 1, 1, "Привет"),
        edited,
        deleted,
        forwarded,
        rich,
        purged,
    ])
    .unwrap();
    assert_eq!(got, fixture()["messages"]);
    // Старый номер сообщения - внутреннее дело переноса (T-56-09-03).
    let text = got.to_string().to_lowercase();
    assert!(!text.contains("legacy"), "{text}");
}

#[test]
fn reply_to_deleted_serializes_as_fixture() {
    assert_eq!(
        serde_json::to_value(deleted_reply()).unwrap(),
        fixture()["replyTo"]
    );
}

#[test]
fn conversation_with_pinned_message_serializes_as_fixture() {
    let conv = ImConversationDto {
        id: 7,
        kind: "room".into(),
        title: Some("Общая".into()),
        last_seq: 5,
        last_read_seq: 2,
        read_only: false,
        left_seq: None,
        my_role: Some("member".into()),
        archived: false,
        read_only_reason: None,
        pinned_at_utc: None,
        peer_user_id: None,
        peer_full_name: None,
        last_message: Some(ImLastMessageDto {
            kind: "text".into(),
            author_user_id: Some(1),
            body_text: String::new(),
            created_at_utc: 1_700_000_200,
            author_full_name: None,
            deleted: true,
        }),
        unread_count: 1,
        unread_mention_count: 0,
        unread_reaction_count: 0,
        last_rev: 0,
        peer_last_read_seq: None,
        member_names: vec!["Иванов И.И.".into(), "Петров П.П.".into()],
        member_count: None,
        pinned_message: Some(ImPinnedMessageDto {
            id: 4,
            seq: 4,
            author_full_name: Some("Иванов И.И.".into()),
            preview: "Из другой беседы".into(),
        }),
        muted: false,
        request_id: None,
        can_pin: false,
    };
    assert_eq!(
        serde_json::to_value(conv).unwrap(),
        fixture()["conversation"]
    );
}

#[test]
fn message_info_frozen_serializes_as_fixture() {
    let info = ImMessageInfoDto {
        readers: vec![ImInfoReaderDto {
            user_id: 2,
            full_name: "Петров П.П.".into(),
            read_at_utc: Some(1_700_000_100),
            time_unknown: false,
            is_desktop_admin: false,
        }],
        frozen: true,
        ..Default::default()
    };
    assert_eq!(
        serde_json::to_value(info).unwrap(),
        fixture()["messageInfoFrozen"]
    );
}
