use std::error::Error;

use sc_rs_v2::{Client, PageParams};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let client_id = std::env::var("SOUNDCLOUD_CLIENT_ID")?;
    let client = Client::builder().client_id(client_id).build()?;
    let mut results = client.search_tracks("ambient", &PageParams::new().limit(5))?;

    while let Some(page) = results.next_page().await? {
        for track in page.collection {
            println!("{} — {}", track.id, track.title);
        }
    }
    Ok(())
}
