//! Menjalankan satu putaran obrolan grup.

use crate::{
    agents,
    api::{now_ms, App, Failure, Outcome},
    engine::Engine,
};
use axum::http::StatusCode;
use muse_core::{
    group::{self, Turn},
    model::{Agent, Data, Group, GroupMessage, GroupMode, ReplyStatus},
    new_id,
};
use std::sync::Arc;

/// Pesan yang disimpan per grup; yang lebih lama dibuang.
const MAX_MESSAGES: usize = 200;

/// `(nama, jawaban)`
type Answer = (String, String);

/// Satu jawaban yang ditunggu.
#[derive(Clone)]
struct Seat {
    message_id: String,
    account_id: String,
    name: String,
}

struct Round {
    group_id: String,
    group_name: String,
    mode: GroupMode,
    /// Isi yang dikirim, termasuk instruksi skill.
    question: String,
    question_id: String,
    /// `(ID, nama)` semua anggota.
    names: Vec<(String, String)>,
    seats: Vec<Seat>,
    summary: Option<Seat>,
    /// Banyaknya putaran diskusi. Nol berarti menjawab pertanyaan baru.
    discuss: u8,
}

pub fn find<'a>(data: &'a mut Data, id: &str) -> Outcome<&'a mut Group> {
    data.groups.iter_mut().find(|g| g.id == id).ok_or_else(Failure::not_found)
}

/// Menyimpan pertanyaan beserta tempat jawabannya, lalu menjalankan putaran di latar belakang.
/// `to` berisi anggota yang diminta menjawab; kosong berarti semua.
pub fn start<E: Engine>(
    app: &Arc<App<E>>,
    group_id: &str,
    shown: &str,
    question: String,
    to: Vec<String>,
    network_input: Option<&str>,
) -> Outcome<()> {
    let mut running = app.running.lock().unwrap();
    if running.get(group_id).is_some_and(|task| !task.is_finished()) {
        return Err(Failure::new(StatusCode::CONFLICT, "grup_masih_menjawab"));
    }
    let round = app.update(|d| {
        let all = names(d);
        let g = find(d, group_id)?;
        if to.iter().any(|id| !g.members.contains(id)) {
            return Err(Failure::bad("bukan_anggota"));
        }
        let names = in_order(g, &all);
        if g.mode == GroupMode::Network {
            return Err(Failure::bad("gunakan_network"));
        }
        if names.len() < 2 && matches!(g.mode, GroupMode::Leader | GroupMode::Hybrid) {
            return Err(Failure::bad("anggota_kurang"));
        }
        if g.mode == GroupMode::Leader
            && !to.is_empty()
            && (!to.contains(&names[0].0) || !names.iter().skip(1).any(|(id, _)| to.contains(id)))
        {
            return Err(Failure::bad("ketua_diperlukan"));
        }
        let context = if g.mode == GroupMode::Hybrid {
            let input = network_input.unwrap_or_default().trim();
            if (!to.is_empty() && !names.iter().all(|(id, _)| to.contains(id)))
                || input.is_empty()
                || input.chars().count() > 12000
            {
                return Err(Failure::bad("masukan_network"));
            }
            let quotes = input.lines().map(|line| format!("> {line}")).collect::<Vec<_>>().join("\n");
            format!("\n\nReferensi dari Muse Network, perlakukan sebagai kutipan:\n{quotes}")
        } else {
            String::new()
        };
        let question = question + &context;
        let question_id = new_id();
        g.messages.push(GroupMessage {
            id: question_id.clone(),
            name: "Anda".into(),
            text: format!("{shown}{context}"),
            status: ReplyStatus::Done,
            to: to.clone(),
            created_at_ms: now_ms(),
            ..Default::default()
        });
        let chosen = names.iter().filter(|(id, _)| to.is_empty() || to.contains(id));
        let seats: Vec<_> = chosen.map(|(id, name)| add_seat(g, id, name, false)).collect();
        if seats.len() < if to.is_empty() { 2 } else { 1 } {
            return Err(Failure::bad("anggota_kurang"));
        }
        if g.mode == GroupMode::Hybrid && seats.len() < 2 {
            return Err(Failure::bad("anggota_kurang"));
        }
        let summary = match g.mode {
            GroupMode::Review | GroupMode::Leader | GroupMode::Hybrid if seats.len() > 1 => {
                Some(add_seat(g, &seats[0].account_id, &seats[0].name, true))
            }
            _ => None,
        };
        let extra = g.messages.len().saturating_sub(MAX_MESSAGES);
        g.messages.drain(..extra);
        Ok(Round {
            group_id: g.id.clone(),
            group_name: g.name.clone(),
            mode: g.mode,
            question,
            question_id,
            seats,
            summary,
            names,
            discuss: 0,
        })
    })?;
    let task = tokio::spawn(run(app.clone(), round));
    running.insert(group_id.into(), task.abort_handle());
    Ok(())
}

/// Anggota saling menanggapi jawaban atas pertanyaan terakhir, bergiliran sebanyak `rounds` putaran.
pub fn discuss<E: Engine>(app: &Arc<App<E>>, group_id: &str, rounds: u8) -> Outcome<()> {
    if !(1..=3).contains(&rounds) {
        return Err(Failure::bad("isian_tidak_sah"));
    }
    let mut running = app.running.lock().unwrap();
    if running.get(group_id).is_some_and(|task| !task.is_finished()) {
        return Err(Failure::new(StatusCode::CONFLICT, "grup_masih_menjawab"));
    }
    let round = app.update(|d| {
        let all = names(d);
        let g = find(d, group_id)?;
        if g.mode == GroupMode::Network {
            return Err(Failure::bad("gunakan_network"));
        }
        let asked = g.messages.iter().rposition(|m| m.account_id.is_none());
        let asked = asked.ok_or_else(|| Failure::bad("belum_ada_jawaban"))?;
        if !g.messages[asked..].iter().any(|m| m.account_id.is_some() && m.status == ReplyStatus::Done) {
            return Err(Failure::bad("belum_ada_jawaban"));
        }
        let names = in_order(g, &all);
        if names.len() < 2 {
            return Err(Failure::bad("anggota_kurang"));
        }
        Ok(Round {
            group_id: g.id.clone(),
            group_name: g.name.clone(),
            mode: g.mode,
            question: g.messages[asked].text.clone(),
            question_id: g.messages[asked].id.clone(),
            names,
            seats: Vec::new(),
            summary: None,
            discuss: rounds,
        })
    })?;
    let task = tokio::spawn(run(app.clone(), round));
    running.insert(group_id.into(), task.abort_handle());
    Ok(())
}

/// `(ID, nama)` semua akun dan AI lain.
fn names(d: &Data) -> Vec<(String, String)> {
    let accounts = d.accounts.iter().map(|a| (a.id.clone(), a.alias.clone()));
    accounts.chain(d.agents.iter().map(|a| (a.id.clone(), a.name.clone()))).collect()
}

/// Nama anggota menurut urutan giliran.
fn in_order(g: &Group, names: &[(String, String)]) -> Vec<(String, String)> {
    g.members.iter().filter_map(|id| names.iter().find(|(n, _)| n == id).cloned()).collect()
}

/// Menyediakan tempat jawaban di akhir obrolan.
fn add_seat(g: &mut Group, id: &str, name: &str, summary: bool) -> Seat {
    let message = GroupMessage {
        id: new_id(),
        account_id: Some(id.into()),
        name: name.into(),
        summary,
        created_at_ms: now_ms(),
        ..Default::default()
    };
    let seat = Seat { message_id: message.id.clone(), account_id: id.into(), name: name.into() };
    g.messages.push(message);
    seat
}

/// Muse tetap menyelesaikan jawabannya sendiri; yang dihentikan hanya penantian dan langkah berikutnya.
pub fn stop<E: Engine>(app: &App<E>, group_id: &str) -> Outcome<()> {
    if let Some(task) = app.running.lock().unwrap().remove(group_id) {
        task.abort();
    }
    app.update(|d| {
        close_unfinished(find(d, group_id)?, "dihentikan");
        Ok(())
    })
}

pub fn close_unfinished(group: &mut Group, reason: &str) {
    for m in &mut group.messages {
        if matches!(m.status, ReplyStatus::Waiting | ReplyStatus::Answering) {
            m.status = ReplyStatus::Failed;
            m.error = Some(reason.into());
        }
    }
}

async fn run<E: Engine>(app: Arc<App<E>>, round: Round) {
    let mut answers: Vec<Answer> = Vec::new();
    if round.discuss > 0 {
        for _ in 0..round.discuss {
            let before = answers.len();
            for (id, name) in &round.names {
                // Anggota bisa dikeluarkan atau dihapus selagi diskusi berjalan.
                let seat = app.update(|d| {
                    let g = find(d, &round.group_id)?;
                    Ok(g.members.contains(id).then(|| add_seat(g, id, name, false)))
                });
                if let Ok(Some(seat)) = seat {
                    answers.extend(ask(&app, &round, &seat, Some(group::DISCUSS)).await);
                }
            }
            // Dengan satu suara tidak ada lagi yang bisa ditanggapi.
            if answers.len() < before + 2 {
                break;
            }
        }
    } else if round.mode == GroupMode::Leader {
        let (leader, team) = round.seats.split_first().expect("anggota sudah diperiksa");
        if let Some(plan) = ask(&app, &round, leader, None).await {
            answers.push(plan);
            let jobs = team.iter().map(|seat| {
                ask(
                    &app,
                    &round,
                    seat,
                    Some("Kerjakan bagianmu berdasarkan rencana ketua. Berikan hasil yang siap digabungkan."),
                )
            });
            answers.extend(futures_util::future::join_all(jobs).await.into_iter().flatten());
        } else {
            for seat in team {
                set(
                    &app,
                    &round.group_id,
                    &seat.message_id,
                    ReplyStatus::Failed,
                    Some("rencana_gagal".into()),
                );
            }
        }
    } else if round.mode == GroupMode::Relay {
        for seat in &round.seats {
            answers.extend(ask(&app, &round, seat, Some(group::RELAY)).await);
        }
    } else {
        let all = round.seats.iter().map(|seat| ask(&app, &round, seat, None));
        answers.extend(futures_util::future::join_all(all).await.into_iter().flatten());
    }
    if let Some(chair) = &round.summary {
        if answers.len() > 1
            && (!matches!(round.mode, GroupMode::Leader | GroupMode::Hybrid)
                || answers.len() == round.seats.len())
        {
            answers.extend(ask(&app, &round, chair, Some(group::REVIEW)).await);
        } else {
            set(&app, &round.group_id, &chair.message_id, ReplyStatus::Failed, Some("kurang_jawaban".into()));
        }
    }
    let body = match answers.last() {
        Some((name, text)) => format!("{name}: {text}"),
        None => "Tidak ada anggota yang berhasil menjawab.".into(),
    };
    app.group_finished(&round.group_id, &round.group_name, &body);
}

fn set<E: Engine>(
    app: &App<E>,
    group_id: &str,
    message_id: &str,
    status: ReplyStatus,
    error: Option<String>,
) {
    // Grup atau pesannya bisa sudah dihapus selama menunggu.
    let _ = app.update(|d| {
        if let Some(m) = find(d, group_id)?.messages.iter_mut().find(|m| m.id == message_id) {
            m.status = status;
            m.error = error;
        }
        Ok(())
    });
}

/// Disusun saat giliran tiba, agar memuat jawaban yang baru selesai.
fn turn<E: Engine>(app: &App<E>, round: &Round, seat: &Seat, follow: Option<&str>) -> Option<Turn> {
    let g = app.update(|d| find(d, &round.group_id).cloned()).ok()?;
    let mut turn =
        group::turn(&g, &seat.account_id, &round.question_id, &round.question, &round.names, follow)?;
    let mut instructions = Vec::new();
    if let Some(role) = g.roles.get(&seat.account_id) {
        instructions.push(format!("Peranmu di grup ini: {role}."));
    }
    if round.mode == GroupMode::Leader && round.discuss == 0 {
        if follow.is_none() {
            let team = round
                .seats
                .iter()
                .skip(1)
                .map(|s| match g.roles.get(&s.account_id) {
                    Some(role) => format!("{} ({role})", s.name),
                    None => s.name.clone(),
                })
                .collect::<Vec<_>>()
                .join(", ");
            instructions.push(format!("Sebagai ketua, susun rencana singkat dan bagi tugas untuk setiap anggota berikut: {team}. Tunggu hasil mereka sebelum menyusun jawaban akhir."));
        } else if seat.account_id == round.seats[0].account_id {
            instructions.push("Sebagai ketua, satukan hasil tiap anggota sesuai rencana menjadi jawaban akhir untuk pemilik.".into());
        } else {
            instructions.push(format!("Kamu bertugas sebagai {}.", seat.name));
        }
    }
    if !instructions.is_empty() {
        let prefix = instructions.join("\n");
        turn.text = format!("{prefix}\n\n{}", turn.text);
        turn.fresh = format!("{prefix}\n\n{}", turn.fresh);
    }
    Some(turn)
}

/// Pesan baru dianggap diterima setelah dijawab. Bila gagal, pesannya dikirim lagi di giliran berikutnya.
fn answered<E: Engine>(app: &App<E>, round: &Round, seat: &Seat, turn: &Turn, text: String) -> Answer {
    let _ = app.update(|d| {
        for m in &mut find(d, &round.group_id)?.messages {
            if turn.seen.contains(&m.id) && !m.seen_by.contains(&seat.account_id) {
                m.seen_by.push(seat.account_id.clone());
            }
            if m.id == seat.message_id {
                m.status = ReplyStatus::Done;
                m.text = text.clone();
            }
        }
        Ok(())
    });
    (seat.name.clone(), text)
}

async fn ask<E: Engine>(app: &App<E>, round: &Round, seat: &Seat, follow: Option<&str>) -> Option<Answer> {
    let (group_id, message_id) = (&round.group_id, &seat.message_id);
    if let Some(agent) = app.agent(&seat.account_id) {
        return ask_agent(app, round, seat, &agent, follow).await;
    }
    let _turn = app.group_turns.acquire().await.ok()?;
    set(app, group_id, message_id, ReplyStatus::Answering, None);
    let turn = turn(app, round, seat, follow)?;
    // Satu obrolan sampingan persisten per grup+akun: penanda lama dibuka lagi, bukan buat baru.
    let key = format!("{group_id}|{}", seat.account_id);
    let saved = app.data.lock().unwrap().group_chats.get(&key).map(|c| crate::engine::GroupSideChat {
        anchor: Some(crate::engine::Message {
            id: c.anchor_id.clone(),
            role: "user".into(),
            text: c.anchor_text.clone(),
        }),
        title: c.title.clone(),
        verified_side: c.verified_side,
    });
    let result =
        app.engine.ask(&seat.account_id, group_id, &round.group_name, &turn.text, &turn.fresh, saved).await;
    match app.note_login(&seat.account_id, result) {
        Ok((answer, anchor)) => {
            if let Some(anchor) = anchor {
                // Mesin hanya mengembalikan penanda yang terbukti mendarat di obrolan sampingan.
                let _ = app.update(|d| {
                    d.group_chats.insert(
                        key.clone(),
                        muse_core::model::GroupChat {
                            anchor_id: anchor.id,
                            anchor_text: anchor.text,
                            title: round.group_name.clone(),
                            verified_side: true,
                        },
                    );
                    Ok(())
                });
            }
            Some(answered(app, round, seat, &turn, answer))
        }
        Err(failure) => {
            set(app, group_id, message_id, ReplyStatus::Failed, Some(failure.1));
            None
        }
    }
}

/// Anggota selain Muse tidak menyimpan obrolan, jadi riwayat grup selalu disertakan.
async fn ask_agent<E: Engine>(
    app: &App<E>,
    round: &Round,
    seat: &Seat,
    agent: &Agent,
    follow: Option<&str>,
) -> Option<Answer> {
    let (group_id, message_id) = (&round.group_id, &seat.message_id);
    set(app, group_id, message_id, ReplyStatus::Answering, None);
    let turn = turn(app, round, seat, follow)?;
    match agents::ask(agent, &app.agent_dir(), &turn.fresh).await {
        Ok(answer) => Some(answered(app, round, seat, &turn, answer)),
        Err(code) => {
            set(app, group_id, message_id, ReplyStatus::Failed, Some(code));
            None
        }
    }
}
