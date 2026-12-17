use super::*;

thread_local! {
    static CHUNK_UPLOADS: RefCell<HashMap<String, ChunkUploadState>> = RefCell::new(HashMap::new());

}

// Helper function to get asset metadata
fn get_asset_metadata(key: &str) -> Option<AssetMetadata> {
    ASSETS.with(|assets| {
        let assets_ref = assets.borrow();
        let asset = assets_ref.get(key)?;
        Some(AssetMetadata {
            key: asset.key.clone(),
            content_type: asset.content_type.clone(),
            size: asset.data.len() as u64,
            created_at: asset.created_at,
            modified_at: asset.modified_at,
            description: asset.description.clone(),
            uploaded_by: asset.uploaded_by,
        })
    })
}

// Upload a file (PNG or other) - admin only
#[cfg_attr(test, candid::candid_method(update))]
#[update]
fn upload(args: UploadArgs) -> Result<String, String> {
    let caller = caller();

    if !is_admin(caller) {
        return Err("Unauthorized: Only admins can upload assets".to_string());
    }

    let key = match args.key {
        Some(key) => key,
        None => {
            let extension = if args.content_type == "image/png" {
                "png"
            } else {
                args.content_type.rsplit('/').next().unwrap_or("bin")
            };
            format!("asset-{}.{}", time(), extension)
        }
    };

    let processed_data = normalize_image(&args.content_type, args.data);
    let content_as_string = if args.content_type == "image/svg+xml" {
        match String::from_utf8(processed_data.clone()) {
            Ok(text) => text,
            Err(_) => format!("Invalid SVG content for: {}", key),
        }
    } else {
        format!("Uploaded binary file with key: {}", key)
    };

    let asset = Asset {
        key: key.clone(),
        content_type: args.content_type,
        data: processed_data, // Use the processed data (decoded if needed)
        description: args.description,
        uploaded_by: caller,
        created_at: time(),
        modified_at: time(),
    };

    ASSETS.with(|assets| {
        assets.borrow_mut().insert(key.clone(), asset);
    });
    Ok(content_as_string)
}
// Initialize a chunked upload - admin only
#[cfg_attr(test, candid::candid_method(update))]
#[update]
fn chunk_upload_init(args: ChunkUploadInit) -> Result<String, String> {
    let caller = caller();

    if !is_admin(caller) {
        return Err("Unauthorized: Only admins can upload assets".to_string());
    }

    if args.chunk_size == 0 {
        return Err("Chunk size must be greater than 0".to_string());
    }

    if args.total_size == 0 {
        return Err("Total size must be greater than 0".to_string());
    }

    let key = match args.key {
        Some(key) => key,
        None => {
            let extension = if args.content_type == "image/png" {
                "png"
            } else {
                args.content_type.rsplit('/').next().unwrap_or("bin")
            };
            format!("chunked-asset-{}.{}", time(), extension)
        }
    };

    // Calculate number of chunks
    let num_chunks = args.total_size.div_ceil(args.chunk_size);
    if num_chunks > 65536 {
        return Err("Too many chunks".into());
    }

    // Initialize the upload state
    let now = time();
    let upload_state = ChunkUploadState {
        key: key.clone(),
        content_type: args.content_type.clone(),
        description: args.description.clone(),
        chunk_size: args.chunk_size,
        total_size: args.total_size,
        chunks_received: vec![false; num_chunks],
        data: vec![vec![]; num_chunks],
        created_at: now,
        modified_at: now,
        uploaded_by: caller,
        complete: false,
    };

    CHUNK_UPLOADS.with(|uploads| {
        uploads.borrow_mut().insert(key.clone(), upload_state);
    });

    Ok(key)
}

// Upload a single chunk of a chunked upload - admin only
#[cfg_attr(test, candid::candid_method(update))]
#[update]
fn chunk_upload(chunk: ChunkData) -> Result<ChunkUploadStatus, String> {
    let caller = caller();

    if !is_admin(caller) {
        return Err("Unauthorized: Only admins can upload assets".to_string());
    }

    let status = CHUNK_UPLOADS.with(|uploads| {
        let mut uploads = uploads.borrow_mut();

        if let Some(upload_state) = uploads.get_mut(&chunk.key) {
            // Validate the chunk index
            if chunk.chunk_index >= upload_state.chunks_received.len() {
                return Err(format!(
                    "Invalid chunk index: {}. Total chunks: {}",
                    chunk.chunk_index,
                    upload_state.chunks_received.len()
                ));
            }

            let offset = chunk.chunk_index * upload_state.chunk_size;
            let expected = upload_state
                .chunk_size
                .min(upload_state.total_size - offset);
            let binary_data = if chunk.data.len() == expected {
                chunk.data
            } else {
                base64::decode(&chunk.data).map_err(|_| "Chunk length mismatch")?
            };
            if binary_data.len() != expected {
                return Err("Chunk length mismatch".into());
            }

            upload_state.data[chunk.chunk_index] = binary_data;
            upload_state.chunks_received[chunk.chunk_index] = true;
            upload_state.modified_at = time();

            // Check if all chunks are received
            let all_received = upload_state
                .chunks_received
                .iter()
                .all(|&received| received);
            upload_state.complete = all_received;

            let chunks_received = upload_state
                .chunks_received
                .iter()
                .filter(|&received| *received)
                .count();
            Ok(ChunkUploadStatus {
                key: chunk.key.clone(),
                total_chunks: upload_state.chunks_received.len(),
                chunks_received,
                complete: upload_state.complete,
            })
        } else {
            Err(format!("No upload in progress for key: {}", chunk.key))
        }
    });

    if let Ok(status) = &status {
        if status.complete {
            finalize_chunk_upload(&chunk.key)?;
        }
    }
    status
}
fn finalize_chunk_upload(key: &str) -> Result<(), String> {
    // Get the upload state
    let upload_state = CHUNK_UPLOADS.with(|uploads| {
        let mut uploads = uploads.borrow_mut();
        uploads
            .remove(key)
            .ok_or_else(|| format!("No upload found for key: {}", key))
    })?;

    // Verify upload is complete
    if !upload_state.complete {
        return Err(format!("Upload not complete for key: {}", key));
    }

    // Combine all binary chunks into one binary data
    let total_size = upload_state.data.iter().map(|chunk| chunk.len()).sum();
    let mut combined_data = Vec::with_capacity(total_size);

    for chunk_data in upload_state.data.iter() {
        combined_data.extend_from_slice(chunk_data);
    }

    let asset = Asset {
        key: upload_state.key.clone(),
        content_type: upload_state.content_type,
        data: combined_data, // Store the raw binary data
        description: upload_state.description,
        uploaded_by: upload_state.uploaded_by,
        created_at: upload_state.created_at,
        modified_at: time(), // Update the modified time to now
    };

    ASSETS.with(|assets| {
        assets.borrow_mut().insert(upload_state.key.clone(), asset);
    });

    Ok(())
}

// Get the status of a chunked upload - admin only
#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn chunk_upload_status(key: String) -> Result<ChunkUploadStatus, String> {
    let caller = caller();

    if !is_admin(caller) {
        return Err("Unauthorized: Only admins can check upload status".to_string());
    }

    CHUNK_UPLOADS.with(|uploads| {
        let uploads = uploads.borrow();

        if let Some(upload_state) = uploads.get(&key) {
            let chunks_received = upload_state
                .chunks_received
                .iter()
                .filter(|&received| *received)
                .count();
            Ok(ChunkUploadStatus {
                key: key.clone(),
                total_chunks: upload_state.chunks_received.len(),
                chunks_received,
                complete: upload_state.complete,
            })
        } else {
            Err(format!("No upload found for key: {}", key))
        }
    })
}

// List public asset metadata
#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn list_assets() -> Result<Vec<AssetMetadata>, String> {
    ASSETS.with(|assets| {
        let assets_ref = assets.borrow();

        Ok(assets_ref
            .keys()
            .filter_map(|key| get_asset_metadata(key))
            .collect())
    })
}

// Delete an asset - admin only
#[cfg_attr(test, candid::candid_method(update))]
#[update]
fn delete_asset(key: String) -> Result<(), String> {
    let caller = caller();

    if !is_admin(caller) {
        return Err("Unauthorized: Only admins can delete assets".to_string());
    }

    ASSETS.with(|assets| {
        let mut assets_ref = assets.borrow_mut();

        if !assets_ref.contains_key(&key) {
            return Err(format!("Asset with key '{}' not found", key));
        }

        assets_ref.remove(&key);

        Ok(())
    })
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn get_asset_info(key: String) -> Option<AssetMetadata> {
    get_asset_metadata(&key)
}

// Enhanced HTTP handler for asset serving and downloading with /asset/ path pattern
// Legacy imports may store text-encoded images. Only decode into recognizable image bytes.
fn normalize_image(mime: &str, data: Vec<u8>) -> Vec<u8> {
    if !matches!(mime, "image/png" | "image/svg+xml") {
        return data;
    }
    let recognized =
        |b: &[u8]| b.starts_with(b"\x89PNG") || b.starts_with(b"<?xml") || b.starts_with(b"<svg");
    if recognized(&data) {
        return data;
    }
    if let Ok(decoded) = base64::decode(&data) {
        if recognized(&decoded) {
            return decoded;
        }
    }
    if let Ok(text) = std::str::from_utf8(&data) {
        let hex = text.trim().trim_start_matches("\\x");
        if hex.len() % 2 == 0 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            let decoded: Vec<_> = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect();
            if recognized(&decoded) {
                return decoded;
            }
        }
    }
    data
}

fn layered_svg(path: &str) -> Option<Vec<u8>> {
    let id = path
        .strip_suffix(".svg")
        .unwrap_or(path)
        .parse::<u64>()
        .ok()?;
    let layers = NFTS.with(|n| {
        n.borrow()
            .get(&id)
            .filter(|nft| nft.metadata.is_layered)?
            .metadata
            .layers
            .clone()
    })?;
    let mut svg = String::from(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="800" height="800" viewBox="0 0 2160 2160">"#,
    );
    for layer in layers {
        let name = layer
            .split_once(':')
            .map_or(layer.as_str(), |(_, name)| name);
        let safe = name
            .replace('&', "&amp;")
            .replace('"', "&quot;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        svg.push_str(&format!(r#"<image href="asset/{safe}"/>"#));
    }
    svg.push_str("</svg>");
    Some(svg.into_bytes())
}

const PAGE: usize = 1_900_000;
fn page(key: &str, data: &[u8], index: usize) -> StreamingCallbackHttpResponse {
    let start = index.saturating_mul(PAGE).min(data.len());
    let end = start.saturating_add(PAGE).min(data.len());
    StreamingCallbackHttpResponse {
        body: data[start..end].to_vec(),
        token: (end < data.len()).then(|| StreamingCallbackToken {
            key: key.into(),
            index: index + 1,
            content_encoding: "identity".into(),
            sha256: None,
        }),
    }
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn http_request_streaming_callback(token: StreamingCallbackToken) -> StreamingCallbackHttpResponse {
    // Queries cannot keep a temporary streaming buffer between calls.
    ASSETS.with(|store| {
        let store = store.borrow();
        let data = store.get(&token.key).map_or(&[][..], |a| a.data.as_slice());
        page(&token.key, data, token.index)
    })
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn http_request(request: HttpRequest) -> HttpResponse {
    let (path, query) = request.url.split_once('?').unwrap_or((&request.url, ""));
    let key = path.trim_start_matches('/');
    let mut response = HttpResponse {
        status_code: 200,
        body: vec![],
        streaming_strategy: None,
        headers: vec![
            ("Access-Control-Allow-Origin".into(), "*".into()),
            ("Access-Control-Allow-Methods".into(), "GET, OPTIONS".into()),
            (
                "Access-Control-Allow-Headers".into(),
                "Content-Type, Accept, X-Requested-With".into(),
            ),
        ],
    };
    if request.method == "OPTIONS" {
        return response;
    }
    if let Some(svg) = layered_svg(key) {
        response
            .headers
            .push(("Content-Type".into(), "image/svg+xml; charset=UTF-8".into()));
        response.body = svg;
        return response;
    }
    ASSETS.with(|store| {
        let store = store.borrow();
        let Some(asset) = store.get(key) else {
            response.status_code = 404;
            response.body = b"Asset not found".to_vec();
            return response;
        };
        let headers = &mut response.headers;
        let etag = format!("\\\"{}-{}\\\"", asset.modified_at, asset.data.len());
        headers.push(("ETag".into(), etag.clone()));
        headers.push(("Cache-Control".into(), "public, max-age=3600".into()));
        if request
            .headers
            .iter()
            .any(|(k, v)| k.eq_ignore_ascii_case("if-none-match") && v == &etag)
        {
            response.status_code = 304;
            return response;
        }
        headers.push(("Content-Type".into(), asset.content_type.clone()));
        if query.split('&').any(|q| q == "download=true") {
            let filename = key.replace(['"', '\\', '\r', '\n'], "_");
            headers.push((
                "Content-Disposition".into(),
                format!("attachment; filename=\\\"{filename}\\\""),
            ));
        }
        let first = page(key, &asset.data, 0);
        response.streaming_strategy = first.token.map(|token| StreamingStrategy::Callback {
            callback: StreamingCallback,
            token,
        });
        response.body = first.body;
        response
    })
}
