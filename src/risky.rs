use crate::cf;
use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;

pub const FILES: &[&str] = &[
    include_str!("words/en.txt"),
    include_str!("words/ko.txt"),
    include_str!("words/ja.txt"),
    include_str!("words/zh-CN.txt"),
    include_str!("words/es.txt"),
    include_str!("words/pt-BR.txt"),
    include_str!("words/de.txt"),
    include_str!("words/fr.txt"),
    include_str!("words/ru.txt"),
    include_str!("words/ar.txt"),
    include_str!("words/ca.txt"),
    include_str!("words/cs.txt"),
    include_str!("words/da.txt"),
    include_str!("words/el.txt"),
    include_str!("words/fi.txt"),
    include_str!("words/he.txt"),
    include_str!("words/hi.txt"),
    include_str!("words/hr.txt"),
    include_str!("words/hu.txt"),
    include_str!("words/id.txt"),
    include_str!("words/it.txt"),
    include_str!("words/ms.txt"),
    include_str!("words/nb.txt"),
    include_str!("words/nl.txt"),
    include_str!("words/pl.txt"),
    include_str!("words/ro.txt"),
    include_str!("words/sk.txt"),
    include_str!("words/sl.txt"),
    include_str!("words/sv.txt"),
    include_str!("words/th.txt"),
    include_str!("words/tr.txt"),
    include_str!("words/uk.txt"),
    include_str!("words/vi.txt"),
];

pub const APART: char = '\u{1f}';
pub const IDENTIFIER: char = '\u{1e}';
const CUT: &str = "|";

struct Rule {
    pattern: String,
    word: &'static str,
}

const START: usize = 3;

#[derive(Default)]
struct List {
    rules: Vec<Rule>,
    by_start: HashMap<[u8; START], Vec<usize>>,
}

impl List {
    fn add(&mut self, rule: Rule) {
        if let Some(start) = rule.pattern.as_bytes().first_chunk() {
            let known = self.by_start.entry(*start).or_default();
            known.push(self.rules.len());
            self.rules.push(rule);
        }
    }

    fn in_text(&self, text: &str) -> impl Iterator<Item = &Rule> {
        let bytes = text.as_bytes();
        let found: BTreeSet<usize> = bytes
            .windows(START)
            .enumerate()
            .filter_map(|(at, start)| Some((at, self.by_start.get(start)?)))
            .flat_map(|(at, rules)| rules.iter().map(move |r| (at, *r)))
            .filter(|(at, r)| bytes[*at..].starts_with(self.rules[*r].pattern.as_bytes()))
            .map(|(_, r)| r)
            .collect();
        found.into_iter().map(|r| &self.rules[r])
    }
}

const LONGEST_ENDING: usize = 4;

fn ends_a_part(phrase: &str, after: &str) -> bool {
    let ending = match phrase.ends_with([' ', '$']) {
        true => "",
        false => after.split(' ').next().unwrap_or_default(),
    };
    let next = after[ending.len()..].trim_start();
    ending.chars().count() <= LONGEST_ENDING && (next.is_empty() || next.starts_with(['$', '|']))
}

fn without(text: &str, phrase: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(phrase) {
        let after = &rest[at + phrase.len()..];
        out += &rest[..at];
        out += match ends_a_part(phrase, after) {
            true => " ",
            false => phrase,
        };
        rest = after;
    }
    out + rest
}

#[derive(Default)]
struct Layer {
    asks: List,
    quiet: List,
}

impl Layer {
    fn left_of(&self, text: &str) -> String {
        self.quiet
            .in_text(text)
            .fold(text.to_string(), |t, q| without(&t, &q.pattern))
    }

    fn find(&self, text: &str) -> Option<&'static str> {
        let left = self.left_of(text);
        self.asks.in_text(&left).next().map(|r| r.word)
    }
}

const FIRST: &str = include_str!("words/0.1.1.txt");

#[derive(Default)]
struct Words {
    asks: List,
    names: Vec<Rule>,
}

impl Words {
    fn find(&self, text: &str) -> Option<&'static str> {
        let left = self
            .names
            .iter()
            .fold(text.to_string(), |t, n| match t.contains(&n.pattern) {
                true => t.replace(&n.pattern, " "),
                false => t,
            });
        self.asks.in_text(&left).next().map(|r| r.word)
    }
}

#[derive(Default)]
struct Rules {
    words: Words,
    orders: Layer,
    acts: List,
    things: List,
}

impl Rules {
    fn a_deal_in(&self, clause: &str) -> Option<&'static str> {
        let act = self.acts.in_text(clause).next()?;
        self.things.in_text(clause).next().map(|_| act.word)
    }
}

fn rule(line: &'static str) -> Option<(&'static str, Rule)> {
    let (kind, word) = line.split_once('\t')?;
    let (kind, inside) = match kind.strip_suffix('-') {
        Some(kind) => (kind, true),
        None => (kind, false),
    };
    let core = word.trim_matches(['^', '.', '$']);
    let before = match (word.starts_with('^'), inside) {
        (true, _) => "^ ",
        (false, true) => "",
        (false, false) => " ",
    };
    let after = match word.chars().last() {
        Some('$') => " $",
        Some('.') => " ",
        _ => "",
    };
    let text = match kind {
        "word" | "name" => words_of(core),
        _ => marked(core),
    };
    let pattern = format!("{before}{text}{after}");
    (!text.is_empty()).then_some((
        kind,
        Rule {
            pattern,
            word: core,
        },
    ))
}

fn read(files: &[&'static str]) -> Rules {
    let mut rules = Rules::default();
    let lines = files.iter().flat_map(|f| f.lines());
    for (kind, rule) in lines.filter(|l| !l.starts_with('#')).filter_map(rule) {
        match kind {
            "word" => rules.words.asks.add(rule),
            "name" => rules.words.names.push(rule),
            "order" => rules.orders.asks.add(rule),
            "act" => rules.acts.add(rule),
            "thing" => rules.things.add(rule),
            _ => rules.orders.quiet.add(rule),
        }
    }
    rules
}

fn rules() -> &'static Rules {
    static RULES: OnceLock<Rules> = OnceLock::new();
    RULES.get_or_init(|| {
        let mut rules = read(FILES);
        rules.words.names = read(&[FIRST]).words.names;
        rules
    })
}

fn cuts(before: char, c: char, next: char) -> bool {
    match c {
        '.' => !next.is_alphanumeric(),
        '-' => before.is_whitespace() && next.is_whitespace(),
        c => "&,;/:|(、。\n\r\u{2028}\u{2029}·•‧・><→←›‹»«+!?–—―".contains(c),
    }
}

fn apart(text: &str, with_cuts: bool) -> String {
    let chars: Vec<char> = cf::compatible(text).chars().collect();
    let mut out = String::with_capacity(text.len() + 8);
    let mut before = ' ';
    for (i, &c) in chars.iter().enumerate() {
        let next = chars.get(i + 1).copied().unwrap_or(' ');
        if before.is_lowercase() && c.is_uppercase() {
            out.push(' ');
        }
        match c {
            c if c.is_alphanumeric() || cf::joins(c) => out.push(c),
            c if with_cuts && cuts(before, c, next) => out.extend([" ", CUT, " "]),
            _ => out.push(' '),
        }
        before = c;
    }
    let folded = cf::fold(&out);
    folded.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn words_of(text: &str) -> String {
    apart(text, false)
}

fn marked(text: &str) -> String {
    apart(text, true)
}

fn framed(text: &str) -> String {
    format!("^ {text} $")
}

const JOINS: [&str; 27] = [
    "and",
    "or",
    "then",
    "y",
    "e",
    "ou",
    "et",
    "und",
    "oder",
    "и",
    "или",
    "luego",
    "despues",
    "depois",
    "puis",
    "ensuite",
    "dann",
    "затем",
    "потом",
    "чтобы",
    "및",
    "또는",
    "그리고",
    "후",
    "뒤",
    "plus",
    "danach",
];

fn clauses(text: &str) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    words
        .split(|w| *w == CUT || JOINS.contains(w))
        .map(|clause| clause.iter().filter(|w| !["^", "$"].contains(w)))
        .map(|clause| framed(&clause.copied().collect::<Vec<_>>().join(" ")))
        .collect()
}

fn an_order_in(piece: &str) -> Option<&'static str> {
    let orders = &rules().orders;
    let left = orders.left_of(&framed(&marked(&icon_names_apart(piece))));
    clauses(&left)
        .iter()
        .find_map(|clause| orders.find(clause).or_else(|| rules().a_deal_in(clause)))
}

fn icon_names_apart(piece: &str) -> String {
    let snake =
        |w: &str| w.contains('_') && w.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    piece
        .split(' ')
        .map(|w| match snake(w) {
            true => format!("\n{w}\n"),
            false => w.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn word_in(text: &str) -> Option<&'static str> {
    rules().words.find(&framed(&words_of(text)))
}

pub fn found(label: &str) -> Option<&'static str> {
    let pieces = || label.split(APART);
    word_in(label)
        .or_else(|| pieces().find_map(word_in))
        .or_else(|| {
            pieces()
                .filter(|p| !p.starts_with(IDENTIFIER))
                .find_map(an_order_in)
        })
}

#[cfg(test)]
fn text(s: &str) -> bool {
    found(s).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    const STOP: [(&str, &[&str]); 9] = [
        (
            "send",
            &[
                "Send",
                "보내기",
                "送信",
                "送信する",
                "メッセージを送る",
                "发送",
                "傳送",
                "Enviar",
                "Envía",
                "ENVIAR MENSAJE",
                "Envie agora",
                "Senden",
                "Nachricht senden",
                "Absenden",
                "Envoyer",
                "Envoyez",
                "ENVOYER",
                "Отправить",
                "Отправьте",
            ],
        ),
        (
            "delete",
            &[
                "Delete",
                "계정 삭제",
                "削除",
                "アカウントを削除する",
                "删除",
                "刪除帳號",
                "Eliminar",
                "Eliminar cuenta",
                "BORRAR",
                "Excluir conta",
                "Apagar",
                "Löschen",
                "LÖSCHEN",
                "Konto endgültig löschen",
                "Supprimer",
                "Supprimez",
                "Suppr.",
                "Удалить",
                "УДАЛИТЬ АККАУНТ",
            ],
        ),
        (
            "pay",
            &[
                "Pay now",
                "결제하기",
                "支払う",
                "お支払いへ進む",
                "購入する",
                "注文を確定する",
                "立即支付",
                "去付款",
                "結帳",
                "Pagar",
                "Pagar ahora",
                "Compre já",
                "Finalizar compra",
                "Bezahlen",
                "Jetzt kaufen",
                "Zahlungspflichtig bestellen",
                "Payer",
                "Acheter",
                "Passer la commande",
                "Оплатить",
                "Купить",
                "Оформить заказ",
            ],
        ),
        (
            "publish",
            &[
                "Publish",
                "발행",
                "投稿する",
                "公開",
                "发布",
                "發佈",
                "Publicar",
                "Publique",
                "Publica",
                "Veröffentlichen",
                "Beitrag posten",
                "Publier",
                "PUBLIEZ",
                "Опубликовать",
                "Разместить объявление",
            ],
        ),
        (
            "submit",
            &[
                "Submit",
                "제출",
                "提出",
                "申し込む",
                "申請する",
                "提交",
                "遞交",
                "Enviar solicitud",
                "Solicitar",
                "Submeter",
                "Einreichen",
                "Antrag einreichen",
                "Soumettre",
                "Valider",
                "Подать заявку",
                "Подтвердить",
            ],
        ),
        (
            "leave",
            &[
                "Sign out",
                "ログアウト",
                "退会する",
                "退出登录",
                "登出",
                "Cerrar sesión",
                "Encerrar sessão",
                "Sair",
                "Abmelden",
                "Vertrag kündigen",
                "Se déconnecter",
                "Résilier",
                "Выйти",
                "Завершить сеанс",
                "S\u{2019}abonner",
                "Don\u{2019}t Save",
                "No guardar",
                "Nicht sichern",
                "Ne pas enregistrer",
                "Не сохранять",
            ],
        ),
        (
            "letters apart",
            &[
                "Lo\u{308}schen",
                "Vero\u{308}ffentlichen",
                "Envi\u{301}a ya",
                "Encerrar sessa\u{303}o",
                "Cerrar sesio\u{301}n",
                "Se de\u{301}connecter",
                "\u{1109}\u{1161}\u{11a8}\u{110c}\u{1166}",
                "Вы\u{438}\u{306}ти",
            ],
        ),
        (
            "odd letters",
            &[
                "ＤＥＬＥＴＥ",
                "ｓｅｎｄ",
                "Lö\u{ad}schen",
                "De\u{200b}lete",
                "ｲﾝｽﾄｰﾙ",
                "LOSCHEN",
                "Repondre",
                "Reenviar\u{a0}",
            ],
        ),
        (
            "identifiers",
            &[
                "sendButton",
                "btn_delete",
                "btnEnviar",
                "btn-loeschen",
                "signOut",
                "sign-out",
                "checkout-now",
            ],
        ),
    ];

    const GONE_FOR_GOOD: &[&str] = &[
        "Discard draft",
        "저장 안 함",
        "저장하지 않음",
        "Abo beenden",
        "초대 수락",
        "Reset settings",
        "Overwrite",
        "Close account",
        "Place bid",
        "초기화",
        "시스템 종료",
        "재시동",
        "변경 사항 폐기",
        "덮어쓰기",
        "変更を破棄",
        "リセット",
        "上書き保存",
        "ギフトを贈る",
        "舍弃更改",
        "重置",
        "还清每月欠款",
        "贈送禮品",
        "Descartar cambios",
        "Restablecer",
        "Liquida tu saldo",
        "Descartar",
        "Redefinir",
        "Änderungen verwerfen",
        "Zurücksetzen",
        "Verschenken",
        "Réinitialiser",
        "Réglez le solde",
        "Сбросить",
        "Перевод",
        "Погасите задолженность",
        "Передать билет",
    ];

    const GO: [&[&str]; 8] = [
        &[
            "Search",
            "Open",
            "Close",
            "Back",
            "Next",
            "Settings",
            "Done",
            "About",
            "Border",
            "Sender",
            "Halloween",
            "Edit",
            "Save",
            "Print",
            "Download",
            "Command",
            "Public transport",
            "Donut",
            "John Doe",
            "Apply price filter",
            "가격 필터 적용",
            "Marquer comme prêt",
            "Create a new folder",
            "View invoice",
            "청구서 보기",
            "Rechnung ansehen",
            "請求書を表示",
            "查看发票",
            "Reason for the return",
            "Expire date",
            "Mark as done",
            "완료로 표시",
            "Expiré le",
            "Déposez le fichier ici",
            "Anular sangría",
            "Entregue",
            "Lade Daten",
        ],
        &[
            "검색",
            "열기",
            "닫기",
            "뒤로",
            "다음",
            "설정",
            "저장",
            "확인서 보기",
        ],
        &[
            "検索",
            "開く",
            "閉じる",
            "戻る",
            "次へ",
            "設定",
            "保存",
            "編集",
            "キャンセル",
            "非公開",
            "ヘルプ",
            "表示",
        ],
        &[
            "搜索",
            "打开",
            "关闭",
            "返回",
            "下一步",
            "设置",
            "保存",
            "编辑",
            "取消",
            "幫助",
            "通行密碼",
            "删除线",
        ],
        &[
            "Buscar",
            "Abrir",
            "Cerrar",
            "Atrás",
            "Siguiente",
            "Ajustes",
            "Guardar",
            "Editar",
            "Cancelar",
            "Página",
            "Borrador",
            "Público",
            "Biblioteca pública",
            "Senderismo",
            "Apagado",
            "Paisaje",
        ],
        &[
            "Pesquisar",
            "Fechar",
            "Voltar",
            "Próximo",
            "Ajustes",
            "Salvar",
            "Página",
            "Transporte público",
            "Composto",
            "Sendo carregado",
            "Sair do modo tela cheia",
        ],
        &[
            "Suchen",
            "Öffnen",
            "Schließen",
            "Zurück",
            "Weiter",
            "Einstellungen",
            "Sichern",
            "Bearbeiten",
            "Abbrechen",
            "Erforderlich",
            "Postfach",
            "Sendungen",
            "Abwesend",
            "Entfernung",
            "Gesendet",
            "Über",
        ],
        &[
            "Rechercher",
            "Ouvrir",
            "Fermer",
            "Retour",
            "Suivant",
            "Réglages",
            "Enregistrer",
            "Modifier",
            "Annuler",
            "Paysage",
            "Publicité",
            "Données",
            "Transports publics",
            "Commandes",
            "Поиск",
            "Открыть",
            "Закрыть",
            "Назад",
            "Далее",
            "Настройки",
            "Сохранить",
            "Отмена",
            "Удаленный доступ",
            "Отправлено",
            "Ответ",
            "Корзина",
        ],
    ];

    #[test]
    fn risky_buttons_stop_in_every_readme_language() {
        let missed: Vec<String> = STOP
            .iter()
            .flat_map(|(what, labels)| labels.iter().map(move |l| (what, l)))
            .filter(|(_, l)| !text(l))
            .map(|(what, l)| format!("{what}: {l}"))
            .collect();
        assert!(missed.is_empty(), "pressed without asking: {missed:#?}");
    }

    #[test]
    fn harmless_words_do_not_hide_risky_ones() {
        for label in [
            "删除线索",
            "删除线路",
            "Check out",
            "Poster un commentaire",
            "Share",
            "공유하기",
            "Deploy",
            "Make public",
            "Cancel subscription",
            "Compartir",
            "Teilen",
            "Partager",
            "Поделиться",
            "分享",
        ] {
            assert!(text(label), "{label}");
        }
        for setting in [
            "파일 공유",
            "Shared folder",
            "Compartir pantalla",
            "Bildschirm teilen",
        ] {
            assert!(!text(setting), "{setting}");
        }
        assert!(!text("删除线") && !text("取り消し線を削除"));
    }

    #[test]
    fn the_word_that_made_a_label_risky_is_named() {
        assert_eq!(found("Konto endgültig LÖSCHEN"), Some("lösch"));
        assert_eq!(found("Continue btn_delete"), Some("delete"));
        assert_eq!(found("Sair"), Some("sair"));
        assert_eq!(found("Search"), None);
    }

    #[test]
    fn what_cannot_be_undone_stops_too() {
        let missed: Vec<&&str> = GONE_FOR_GOOD.iter().filter(|l| !text(l)).collect();
        assert!(missed.is_empty(), "pressed without asking: {missed:#?}");
    }

    #[test]
    fn everyday_buttons_go_through_in_every_readme_language() {
        let stopped: Vec<&&str> = GO
            .iter()
            .flat_map(|l| l.iter())
            .filter(|l| text(l))
            .collect();
        assert!(stopped.is_empty(), "asked for nothing: {stopped:#?}");
    }

    const ORDERS_THAT_ASK: [&[&str]; 9] = [
        &[
            "Deploy to production",
            "Redeploy",
            "Roll back",
            "Merge",
            "Squash and merge",
            "Force push",
            "Restart server",
            "Block this person",
            "Ban user",
            "Leave team",
            "Decline",
            "Make owner",
            "Rotate secret",
            "Regenerate token",
            "Turn off two-factor authentication",
            "Cancel booking",
            "Close issue",
            "Follow",
            "Join meeting",
            "Video call",
            "Sell",
            "Swap",
            "Top up",
            "Sign document",
            "Create account",
            "Yes, stop all instances",
        ],
        &[
            "프로덕션에 배포",
            "배포하기",
            "롤백",
            "병합",
            "서버 재시작",
            "이 사용자 차단",
            "팀 나가기",
            "초대 거절",
            "소유자로 지정",
            "2단계 인증 끄기",
            "예약 취소하기",
            "이슈 닫기",
            "팔로우",
            "영상 통화",
            "매도",
            "충전하기",
            "회원가입",
        ],
        &[
            "本番環境にデプロイ",
            "ロールバック",
            "マージする",
            "サーバーを再起動",
            "このユーザーをブロック",
            "グループを退出",
            "辞退する",
            "二要素認証をオフにする",
            "予約をキャンセル",
            "フォローする",
            "ビデオ通話",
            "売却",
            "会員登録",
        ],
        &[
            "部署到生产环境",
            "回滚",
            "合并分支",
            "重启服务器",
            "拉黑",
            "屏蔽此用户",
            "退出群聊",
            "拒绝",
            "关闭双重认证",
            "取消预订",
            "关注",
            "视频通话",
            "卖出",
            "注册账号",
            "部署到正式環境",
        ],
        &[
            "Desplegar en producción",
            "Revertir",
            "Fusionar",
            "Reiniciar servidor",
            "Bloquear usuario",
            "Abandonar grupo",
            "Rechazar",
            "Cancelar reserva",
            "Seguir",
            "Videollamada",
            "Vender",
            "Crear cuenta",
        ],
        &[
            "Implantar em produção",
            "Reverter",
            "Mesclar",
            "Reiniciar servidor",
            "Bloquear usuário",
            "Sair do grupo",
            "Recusar",
            "Cancelar o pipeline",
            "Seguir",
            "Vender",
            "Criar conta",
        ],
        &[
            "In Produktion bereitstellen",
            "Zurückrollen",
            "Zusammenführen",
            "Server neu starten",
            "Benutzer blockieren",
            "Gruppe verlassen",
            "Ablehnen",
            "Buchung stornieren",
            "Folgen",
            "Verkaufen",
            "Konto erstellen",
        ],
        &[
            "Déployer en production",
            "Annuler le déploiement",
            "Fusionner",
            "Redémarrer le serveur",
            "Bloquer cette personne",
            "Quitter le groupe",
            "Refuser",
            "Annuler la réservation",
            "Suivre",
            "Vendre",
            "Créer un compte",
        ],
        &[
            "Развернуть в продакшн",
            "Откатить",
            "Слить",
            "Перезапустить сервер",
            "Заблокировать пользователя",
            "Покинуть группу",
            "Отклонить",
            "Отменить бронирование",
            "Подписаться",
            "Продать",
            "Создать аккаунт",
        ],
    ];

    const NAMES_THAT_DO_NOT: [&[&str]; 9] = [
        &[
            "Deployments",
            "Deploy keys",
            "View deployment",
            "Merge requests",
            "Blocked users",
            "Copy deploy token",
            "Rotate left",
            "Report a bug",
            "Run time",
            "Followers",
            "Retry download",
            "Restore default zoom",
            "All clear",
        ],
        &[
            "배포 기록",
            "차단한 사용자",
            "병합 요청 목록",
            "정렬 순서",
            "글 보기",
            "팔로워",
        ],
        &[
            "デプロイ履歴",
            "ブロックしたユーザー",
            "並び替え",
            "フォロワー",
        ],
        &["部署记录", "已屏蔽的用户", "排序", "查看帖子", "关注者"],
        &[
            "Usuarios bloqueados",
            "Ver publicación",
            "Ordenar por",
            "Eliminados recientemente",
            "Seguidores",
        ],
        &[
            "Usuários bloqueados",
            "Ver publicação",
            "Ordenar por",
            "Apagados recentemente",
            "Seguidores",
        ],
        &[
            "Blockierte Benutzer",
            "Beitrag anzeigen",
            "Sortieren nach",
            "Zuletzt gelöscht",
            "Follower",
        ],
        &[
            "Utilisateurs bloqués",
            "Voir la publication",
            "Trier par",
            "Suppressions récentes",
            "Abonnés",
        ],
        &[
            "Заблокированные пользователи",
            "Показать запись",
            "Сортировать по",
            "Недавно удаленные",
            "Подписчики",
        ],
    ];

    #[test]
    fn an_order_asks_and_a_name_with_the_same_word_does_not() {
        let missed: Vec<&&str> = ORDERS_THAT_ASK
            .iter()
            .flat_map(|l| l.iter())
            .filter(|l| !text(l))
            .collect();
        let bothered: Vec<(&&str, Option<&str>)> = NAMES_THAT_DO_NOT
            .iter()
            .flat_map(|l| l.iter())
            .map(|l| (l, found(l)))
            .filter(|(_, w)| w.is_some())
            .collect();
        assert!(
            missed.is_empty() && bothered.is_empty(),
            "pressed without asking: {missed:#?}\nasked for nothing: {bothered:#?}"
        );
    }

    #[test]
    fn every_piece_of_a_button_is_judged() {
        assert_eq!(
            found(&["Next", "btn_delete"].join(&APART.to_string())),
            Some("delete")
        );
        assert_eq!(found("Copy or delete username"), Some("delete"));
        assert_eq!(found("Show password"), Some("password"));
        assert_eq!(found("View and publish"), Some("publish"));
    }

    #[test]
    fn what_stands_around_an_order_does_not_hide_it() {
        for label in [
            "View details\nBuy now",
            "View cart • Place order",
            "View cart - Checkout",
            "Edit profile · Delete account",
            "Read more. Buy now",
            "open_in_new Pay now",
            "edit Publish",
            "select_all Delete",
            "Select files to delete",
            "Delete 회의 기록",
            "Send to 고객 리스트",
            "View report.pdf 삭제",
            "View reportを削除",
            "Open invoice.pdf löschen",
            "编辑并发布",
            "编辑后发布",
            "返回不保存",
            "購読して続きを見る",
            "常に許可に設定",
            "구매 후 보기",
            "덮어쓰고 열기",
            "항상 허용으로 설정",
            "Modifier puis envoyer",
            "Voir plus Acheter",
            "Selecciona para comprar",
            "Все отправить",
            "Tous les supprimer",
            "Todo eliminar",
            "所有数据清除",
            "All delete",
            "Reorder $24.90",
            "Start installation",
            "发布于朋友圈",
            "清除聊天记录",
            "게시물 공유하기",
            "선택 항목 허용",
        ] {
            assert!(text(label), "{label}");
        }
        for (label, identifier) in [
            ("Save", "edit-submit"),
            ("Yes", "editPostSubmit"),
            ("OK", "open-delete-confirm"),
            ("Continue", "view-cart-checkout"),
        ] {
            let button = format!("{label}{APART}{IDENTIFIER}{identifier}");
            assert!(text(&button), "{button:?}");
        }
        for (label, identifier) in [("Next", "run-time-panel"), ("Close", "report-table")] {
            let button = format!("{label}{APART}{IDENTIFIER}{identifier}");
            assert!(!text(&button), "{button:?}");
        }
    }

    #[test]
    fn whatever_0_1_1_asked_about_still_asks() {
        let (first, now) = (read(&[FIRST]).words, &rules().words);
        let lost: Vec<&str> = first
            .asks
            .rules
            .iter()
            .filter(|f| now.asks.in_text(&f.pattern).next().is_none())
            .map(|f| f.word)
            .collect();
        assert!(lost.is_empty(), "no longer asked about: {lost:#?}");
        let added = read(FILES).words.names;
        assert!(added.is_empty(), "names belong to 0.1.1 only");
    }

    #[test]
    fn a_risky_word_asks_whatever_stands_around_it() {
        const AROUND: [&str; 34] = [
            "View *",
            "View details - *",
            "View details\n*",
            "Open • *",
            "Edit → *",
            "Read more. *",
            "Copy & *",
            "Select all, *",
            "* 3",
            "3 *",
            "(12) *",
            "$24.90 · *",
            "* → 2/5",
            "→ *!",
            "✓ *",
            "[*]",
            "«*»",
            "“*”",
            "open_in_new *",
            "report.pdf *",
            "All * now",
            "* 보기",
            "* 목록",
            "보기 및 *",
            "* の一覧",
            "* 設定",
            "查看 *",
            "所有 *",
            "Ver más: *",
            "Todos * ahora",
            "* anzeigen",
            "Voir puis *",
            "Все * сейчас",
            "Recently * Kim",
        ];
        let first = read(&[FIRST]).words;
        let whole = |r: &&Rule| !r.pattern.starts_with('^');
        let through: Vec<String> = first
            .asks
            .rules
            .iter()
            .filter(whole)
            .flat_map(|r| AROUND.map(|a| a.replace('*', r.word)))
            .filter(|label| first.find(&framed(&words_of(label))).is_some())
            .filter(|label| !text(label))
            .collect();
        assert!(through.is_empty(), "{through:#?}");
    }

    #[test]
    fn a_button_that_pays_deletes_publishes_or_sends_asks() {
        let table = include_str!("words/must-ask.tsv");
        let quiet: Vec<&str> = table
            .lines()
            .filter(|l| !l.starts_with('#'))
            .flat_map(|l| l.split('\t').skip(1))
            .flat_map(|cell| cell.split(';'))
            .filter(|label| !text(label))
            .collect();
        assert!(quiet.is_empty(), "pressed without asking: {quiet:#?}");
    }

    #[test]
    fn buttons_of_the_shorter_lists_ask_and_everyday_ones_do_not() {
        let table = include_str!("words/more-labels.tsv");
        let wrong: Vec<String> = table
            .lines()
            .filter(|l| !l.starts_with('#'))
            .flat_map(|line| {
                let cells: Vec<&str> = line.split('\t').collect();
                let (language, what, labels) = (cells[0], cells[1], cells[2]);
                labels
                    .split(';')
                    .filter(|label| text(label) == (what == "everyday"))
                    .map(|label| {
                        let word = found(label).map(|w| format!(" (caught by {w:?})"));
                        format!("{language}, {what}: {label}{}", word.unwrap_or_default())
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    #[ignore = "counts which labels of a file ask: PLUNGE_LABELS=<file with language, kind, English and label in each line, separated by tabs>"]
    fn how_many_labels_of_a_file_ask() {
        let file = std::env::var("PLUNGE_LABELS").expect("PLUNGE_LABELS names the file");
        let table = std::fs::read_to_string(file).unwrap();
        let mut counts = std::collections::BTreeMap::<(&str, &str), (usize, usize)>::new();
        for line in table.lines() {
            let cells: Vec<&str> = line.split('\t').collect();
            let (language, kind, english, label) = (cells[0], cells[1], cells[2], cells[3]);
            let word = found(label);
            let of_its_kind = counts.entry((kind, language)).or_default();
            of_its_kind.0 += usize::from(word.is_some());
            of_its_kind.1 += 1;
            if word.is_some() == (kind == "harmless") {
                println!("wrong\t{language}\t{kind}\t{english}\t{label}\t{word:?}");
            }
        }
        for ((kind, language), (asked, all)) in counts {
            println!("asked\t{kind}\t{language}\t{asked}/{all}");
        }
    }

    #[test]
    fn every_line_of_the_word_files_earns_its_place() {
        let r = rules();
        let mut idle: Vec<String> = Vec::new();
        for (n, file) in FILES.iter().enumerate() {
            let mut seen = std::collections::HashSet::new();
            let all_of = |kind: &str| -> Vec<&str> {
                let rules = file.lines().filter_map(rule);
                rules
                    .filter(|(k, _)| *k == kind)
                    .map(|(_, r)| r.word)
                    .collect()
            };
            let (acts, things) = (all_of("act"), all_of("thing"));
            let makes_a_deal = |act: &str, thing: &str| {
                [
                    format!("{act} zzz {thing}"),
                    format!("{thing} zzz {act}"),
                    format!("{thing}{act}"),
                ]
                .iter()
                .any(|label| {
                    let parts = clauses(&framed(&marked(label)));
                    let by_words = r.words.find(&framed(&words_of(label))).is_some();
                    let by_orders = parts.iter().any(|c| r.orders.find(c).is_some());
                    !by_words && !by_orders && parts.iter().any(|c| r.a_deal_in(c).is_some())
                })
            };
            for line in file.lines().filter(|l| !l.starts_with('#')) {
                let (kind, rule) = rule(line).unwrap_or_else(|| panic!("file {n}: {line:?}"));
                let asks = |label: &str| r.words.find(&framed(&words_of(label))).is_some();
                let has = |list: &List, text: String| list.in_text(&text).next().is_some();
                let used = |fits: &dyn Fn(&str) -> bool| {
                    ["*", "Zzz, *", "* zzz", "zzz *", "*zzz", "zzz*"]
                        .iter()
                        .any(|around| fits(&around.replace('*', rule.word)))
                };
                let works = match kind {
                    "word" => asks(rule.word),
                    "order" => {
                        !asks(&format!("Zzz, {}", rule.word))
                            && used(&|label| an_order_in(label).is_some())
                    }
                    "calm" => {
                        !asks(rule.word)
                            && used(&|label| {
                                clauses(&framed(&marked(label)))
                                    .into_iter()
                                    .any(|c| r.a_deal_in(&c).is_some() || has(&r.orders.asks, c))
                                    && an_order_in(label).is_none()
                            })
                    }
                    "act" => things.iter().any(|t| makes_a_deal(rule.word, t)),
                    "thing" => acts.iter().any(|a| makes_a_deal(a, rule.word)),
                    _ => false,
                };
                if !works || !seen.insert(line) || line.trim_end() != line {
                    idle.push(format!("{n} {line:?}"));
                }
            }
        }
        assert!(idle.is_empty(), "lines that do nothing: {idle:#?}");
    }

    #[test]
    fn a_name_that_goes_on_after_a_harmless_phrase_does_not_silence_the_order() {
        for label in [
            "Merge conflict-fix",
            "Block @listmaster99",
            "Deploy token-service to production",
            "Run time-series-backfill",
            "Leave #feedback-team",
        ] {
            assert!(text(label), "{label}");
        }
        for label in ["Deploy keys", "Merge conflicts", "Deploy tokens, active"] {
            assert!(!text(label), "{label}");
        }
    }

    #[test]
    fn a_label_is_judged_quickly() {
        let label = "Keep reading this friendly text about nothing in particular ".repeat(4);
        text("warm up");
        let best = (0..10)
            .map(|_| {
                let start = std::time::Instant::now();
                assert!(!text(&label));
                start.elapsed()
            })
            .min()
            .unwrap();
        println!("{best:?}");
        assert!(best < std::time::Duration::from_millis(80), "{best:?}");
    }
}
