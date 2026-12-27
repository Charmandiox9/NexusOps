use super::*;
use futures_util::StreamExt;

const MAX_TAIL: u32 = 5_000;
const MAX_LOG_BYTES: usize = 4 * 1024 * 1024;

/// Stream bounded container logs to `emit`.
///
/// The stream is owned by this future, so dropping the future also drops the
/// Bollard response stream and cancels further client-side polling.
pub async fn logs(
    workspace: &Workspace,
    id: &str,
    tail: u32,
    follow: bool,
    emit: impl FnMut(&str) -> std::io::Result<()>,
) -> Result<(), CoreError> {
    validate_container_id(id)?;

    let (_, client) = workspace.selected_client().await?;
    let options = bollard::query_parameters::LogsOptionsBuilder::default()
        .follow(follow)
        .stdout(true)
        .stderr(true)
        .tail(&tail.min(MAX_TAIL).to_string())
        .build();
    consume(client.logs(id, Some(options)), emit).await
}

async fn consume<T: AsRef<[u8]>>(
    stream: impl futures_util::Stream<Item = Result<T, bollard::errors::Error>>,
    mut emit: impl FnMut(&str) -> std::io::Result<()>,
) -> Result<(), CoreError> {
    futures_util::pin_mut!(stream);
    let mut consumed = 0usize;

    while let Some(item) = stream.next().await {
        let output = item.map_err(|e| operation_error("logs", e))?;
        let bytes = output.as_ref();
        let remaining = MAX_LOG_BYTES.saturating_sub(consumed);
        if remaining == 0 {
            break;
        }
        let bytes = &bytes[..bytes.len().min(remaining)];
        consumed += bytes.len();

        let decoded = String::from_utf8_lossy(bytes);
        let safe: String = decoded
            .chars()
            .filter(|character| !character.is_control() || *character == '\n' || *character == '\t')
            .collect();
        if !safe.is_empty() {
            emit(&safe).map_err(|error| CoreError::Provider(format!("write logs: {error}")))?;
        }
        if consumed >= MAX_LOG_BYTES {
            break;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::stream;

    #[test]
    fn stops_at_byte_budget_without_polling_again() {
        let input = stream::iter([Ok(vec![b'a'; MAX_LOG_BYTES - 2]), Ok(b"bcde".to_vec())])
            .chain(stream::once(async { panic!("read past the limit") }));
        let mut received = 0;
        let mut last = String::new();
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(consume(input, |text| {
                received += text.len();
                last = text.to_owned();
                Ok(())
            }))
            .unwrap();
        assert_eq!(received, MAX_LOG_BYTES);
        assert_eq!(last, "bc");
    }

    #[test]
    fn filters_terminal_controls_and_reports_broken_output() {
        let input = stream::iter([Ok(b"a\x1b\x00\tb\n")]);
        let error = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(consume(input, |text| {
                assert_eq!(text, "a\tb\n");
                Err(std::io::ErrorKind::BrokenPipe.into())
            }))
            .unwrap_err();
        assert!(matches!(error, CoreError::Provider(_)));
    }
}
