use crate::{
    link::Link,
    session::{Call, Cut, Got, Session, Tell, Untold},
};
use anone_mind::wire::{Message, Why};
use std::time::Duration;
use tokio::{
    sync::{mpsc, oneshot},
    time::{Instant, timeout},
};
use uuid::Uuid;

/// For both to say who they are.
const HELLO: Duration = Duration::from_secs(5);

/// Something to say, and where to answer with its ID.
pub type Ask = (Tell, oneshot::Sender<Result<Uuid, Untold>>);

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// The other one is who it should be, and ready.
    Up,
    Got(Got),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    /// The line broke, or nobody came.
    Lost,
    /// One of the two has said goodbye.
    Left(Why),
    Cut(Cut),
    /// Nobody here listens any more.
    Unwanted,
}

/// Talks on `link` until it ends. Everything that is to be said has to come by `asks`.
pub async fn keep(link: Link, call: Call, mut asks: mpsc::Receiver<Ask>, news: mpsc::Sender<News>) -> Over {
    let Link { said, mut heard } = link;
    let start = Instant::now();
    let (mut session, hello) = Session::new(call);
    let greet = async {
        if said.send(hello).await.is_err() {
            return Err(Over::Lost);
        }
        let mut is_known = false;
        while !session.is_ready() {
            let text = heard.recv().await.ok_or(Over::Lost)?;
            session.hear(&text, start.elapsed()).map_err(Over::Cut)?;
            if !is_known {
                is_known = true;
                said.send(session.ready()).await.map_err(|_| Over::Lost)?;
            }
        }
        Ok(())
    };
    match timeout(HELLO, greet).await {
        Ok(Ok(())) => {}
        Ok(Err(end)) => return end,
        Err(_) => return Over::Lost,
    }
    if news.send(News::Up).await.is_err() {
        return Over::Unwanted;
    }

    loop {
        tokio::select! {
            text = heard.recv() => {
                let Some(text) = text else { return Over::Lost };
                match session.hear(&text, start.elapsed()) {
                    Err(cut) => return Over::Cut(cut),
                    Ok(None) => {}
                    Ok(Some(got)) => {
                        let goodbye = match got.message { Message::Leave { why } => Some(why), _ => None };
                        if news.send(News::Got(got)).await.is_err() {
                            return Over::Unwanted;
                        }
                        if let Some(why) = goodbye {
                            return Over::Left(why);
                        }
                    }
                }
            }
            ask = asks.recv() => {
                let Some((tell, reply)) = ask else { return Over::Unwanted };
                let goodbye = match &tell { Tell::Leave(why) => Some(*why), _ => None };
                let told = session.tell(tell, start.elapsed());
                let sent = match told {
                    Ok((id, text)) => said.send(text).await.map(|()| id).map_err(|_| Untold::NoLine),
                    Err(why) => Err(why),
                };
                if sent == Err(Untold::NoLine) {
                    let _ = reply.send(sent);
                    return Over::Lost;
                }
                if let Some(why) = goodbye {
                    // Whoever asked tells the server next, and the other PC hangs up when it hears from there. So this is first.
                    drop(said);
                    while heard.recv().await.is_some() {}
                    let _ = reply.send(sent);
                    return Over::Left(why);
                }
                let _ = reply.send(sent);
            }
        }
    }
}
