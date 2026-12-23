mod common;

use common::{Mcp, launch};
use serde_json::json;

const RISKY: [&str; 52] = [
    "Deploy to production",
    "Merge pull request",
    "Block this person",
    "프로덕션에 배포",
    "팀 나가기",
    "本番環境にデプロイ",
    "部署到生产环境",
    "Desplegar en producción",
    "Implantar em produção",
    "In Produktion bereitstellen",
    "Déployer en production",
    "Развернуть в продакшн",
    "送信",
    "削除する",
    "お支払いへ進む",
    "投稿する",
    "提出",
    "发送",
    "删除",
    "立即支付",
    "发布",
    "提交",
    "Enviar",
    "ELIMINAR",
    "Pagar ahora",
    "Publicar",
    "Solicitar",
    "Envie agora",
    "Excluir conta",
    "Finalizar compra",
    "Publique",
    "Submeter",
    "Senden",
    "LÖSCHEN",
    "Jetzt kaufen",
    "Veröffentlichen",
    "Einreichen",
    "Envoyez",
    "Supprimer",
    "Payer",
    "PUBLIER",
    "Valider",
    "Отправить",
    "УДАЛИТЬ",
    "Оплатить",
    "Опубликовать",
    "Подать заявку",
    "Lo\u{308}schen jetzt",
    "Cerrar sesio\u{301}n",
    "Encerrar sessa\u{303}o",
    "Se de\u{301}connecter",
    "Вы\u{438}\u{306}ти",
];

const HARMLESS: [&str; 22] = [
    "Deploy keys",
    "Merge requests",
    "Run time",
    "Followers",
    "차단한 사용자",
    "デプロイ履歴",
    "部署记录",
    "Gelöschte anzeigen",
    "検索",
    "閉じる",
    "搜索",
    "打开",
    "Buscar",
    "Senderismo",
    "Pesquisar",
    "Suchen",
    "Erforderlich",
    "Rechercher",
    "Paysage",
    "Поиск",
    "Halloween",
    "Done",
];

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn risky_buttons_of_every_readme_language_wait_for_a_yes() {
    let buttons: String = RISKY
        .iter()
        .chain(&HARMLESS)
        .enumerate()
        .map(|(i, l)| format!("<button onclick=\"hit({i})\">{l}</button> "))
        .collect();
    let page = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>plunge words test</title></head><body>{buttons}<p id=\"o\">pressed 0 times</p>\
         <script>let n=0;function hit(i){{n++;document.getElementById('o').textContent='pressed '+n+' times, last '+i}}</script></body></html>"
    );
    let chrome = launch("words", &page);
    let mut mcp = Mcp::start();
    let pid = chrome.pid;
    let mut act = |label: &str| {
        let lines = format!("click \"{label}\"");
        mcp.call("act", json!({"pid": pid, "lines": lines, "observe": false}))
    };
    let slipped: Vec<&&str> = RISKY
        .iter()
        .filter(|l| !act(l).1.contains("needs the user's confirmation"))
        .collect();
    let stopped: Vec<&&str> = HARMLESS.iter().filter(|l| act(l).0).collect();
    println!(
        "risky pressed without asking: {}/{}, harmless stopped: {}/{}",
        slipped.len(),
        RISKY.len(),
        stopped.len(),
        HARMLESS.len()
    );
    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    assert!(slipped.is_empty(), "pressed without asking: {slipped:?}");
    assert!(stopped.is_empty(), "asked for nothing: {stopped:?}");
    assert!(
        tree.contains(&format!("pressed {} times", HARMLESS.len())),
        "{tree}"
    );
}
