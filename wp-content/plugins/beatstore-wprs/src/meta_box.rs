//! Post-editor meta box ("BeatStore Track Options") with CSRF-verified save.

use crate::BeatStoreContext;
use crate::model::{BeatMeta, is_truthy, read_beat_meta, safe_attr, safe_html, write_beat_meta};
use std::sync::Arc;
use wprs_php::{Key, PhpArray, Value as PhpValue};
use wprs_sdk::{MetaBoxPost, MetaBoxRegistration, register_meta_box};

pub fn register_beat_meta_box<C: BeatStoreContext + 'static>(cx: &mut C) {
    register_meta_box(
        cx,
        MetaBoxRegistration {
            id: "beatstore-wprs-track-options".into(),
            title: "BeatStore Track Options".into(),
            post_types: vec!["post".into()],
            context: "normal".into(),
            render: Arc::new(|cx: &mut C, post: &MetaBoxPost| render_meta_box(cx, post)),
            save_post: Some(Arc::new(
                |cx: &mut C, post_id: i64, post_data: &PhpArray| {
                    let _ = handle_save_post(cx, post_id, post_data);
                },
            )),
        },
    );
}

fn nonce_action(post_id: i64) -> String {
    format!("beatstore_wprs_save_beat_{post_id}")
}

fn render_meta_box<C: BeatStoreContext>(cx: &mut C, post: &MetaBoxPost) -> String {
    let meta = read_beat_meta(cx, post.id);
    let nonce = cx.host_create_nonce(&nonce_action(post.id));
    let media_nonce = cx.host_create_nonce("media-form");
    let esc_nonce = safe_attr(cx, &nonce);
    let esc_media_nonce = safe_attr(cx, &media_nonce);

    let checked = |flag: bool| if flag { " checked" } else { "" };

    let audio_url = safe_attr(cx, &meta.audio_url);
    let bpm = safe_attr(cx, &meta.bpm);
    let musical_key = safe_attr(cx, &meta.musical_key);
    let genre = safe_attr(cx, &meta.genre);
    let mood = safe_attr(cx, &meta.mood);
    let producer = safe_attr(cx, &meta.producer);
    let duration = safe_attr(cx, &meta.duration);
    let cover_url = safe_attr(cx, &meta.cover_url);
    let p_mp3 = safe_attr(cx, &meta.price_mp3);
    let p_wav = safe_attr(cx, &meta.price_wav);
    let p_stems = safe_attr(cx, &meta.price_stems);
    let p_excl = safe_attr(cx, &meta.price_exclusive);
    let f_mp3 = safe_attr(cx, &meta.file_mp3);
    let f_wav = safe_attr(cx, &meta.file_wav);
    let f_stems = safe_attr(cx, &meta.file_stems);
    let f_excl = safe_attr(cx, &meta.file_exclusive);
    let help = safe_html(
        cx,
        "Enable catalog listing to show this post in the storefront player and beat lists.",
    );

    format!(
        r#"<div class="beatstore-wprs-metabox" data-post-id="{post_id}" data-media-nonce="{esc_media_nonce}">
<style>
.beatstore-wprs-metabox {{ padding: 8px 4px; }}
.beatstore-wprs-metabox .bs-grid {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(210px, 1fr)); gap: 14px; margin-top: 12px; }}
.beatstore-wprs-metabox .bs-field label {{ display: block; font-weight: 600; margin-bottom: 4px; }}
.beatstore-wprs-metabox .bs-field input[type="text"],
.beatstore-wprs-metabox .bs-field input[type="url"],
.beatstore-wprs-metabox .bs-field input[type="number"] {{ width: 100%; }}
.beatstore-wprs-metabox .bs-toggles {{ display: flex; flex-wrap: wrap; gap: 18px; padding: 10px 12px; background: #f6f7f7; border: 1px solid #dcdcde; border-radius: 4px; }}
.beatstore-wprs-metabox .bs-toggles label {{ font-weight: 600; }}
.beatstore-wprs-metabox .bs-section {{ margin-top: 16px; padding-top: 12px; border-top: 1px solid #dcdcde; }}
.beatstore-wprs-metabox .bs-section h4 {{ margin: 0 0 8px; }}
.beatstore-wprs-metabox .bs-media-row {{ display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }}
.beatstore-wprs-metabox .bs-media-row input[type="text"] {{ flex: 1 1 240px; min-width: 0; }}
.beatstore-wprs-metabox .bs-media-file {{ position: absolute; width: 1px; height: 1px; padding: 0; margin: -1px; overflow: hidden; clip: rect(0,0,0,0); border: 0; }}
.beatstore-wprs-metabox .bs-media-error {{ display: none; color: #b32d2e; margin: 6px 0 0; }}
.beatstore-wprs-metabox .bs-media-error.is-visible {{ display: block; }}
.beatstore-wprs-metabox .bs-media-status {{ display: none; margin: 6px 0 0; color: #50575e; }}
.beatstore-wprs-metabox .bs-media-status.is-visible {{ display: block; }}
.beatstore-wprs-metabox .bs-cover-preview {{ margin-top: 8px; max-width: 160px; border-radius: 4px; border: 1px solid #dcdcde; }}
.beatstore-wprs-metabox .bs-cover-preview[hidden] {{ display: none; }}
</style>
<input type="hidden" name="beatstore_wprs_nonce" value="{esc_nonce}" />
<input type="hidden" name="bs_audio_cleared" id="bs_audio_cleared" value="0" />
<input type="hidden" name="bs_cover_cleared" id="bs_cover_cleared" value="0" />
<p class="description">{help}</p>
<div class="bs-toggles">
  <label><input type="checkbox" name="bs_is_beat" value="1"{is_beat} /> Include in BeatStore catalog</label>
  <label><input type="checkbox" name="bs_featured" value="1"{featured} /> Feature on Home page</label>
  <label><input type="checkbox" name="bs_free_download" value="1"{free} /> Allow free download</label>
</div>
<div class="bs-grid">
  <div class="bs-field" style="grid-column: 1 / -1;">
    <label for="bs_audio_url">Preview Audio (MP3)</label>
    <div class="bs-media-row">
      <input id="bs_audio_url" type="text" name="bs_audio_url" value="{audio_url}" placeholder="/wp-content/uploads/…/preview.mp3" />
      <button type="button" class="button button-primary" id="bs_audio_upload">Upload MP3</button>
      <button type="button" class="button" id="bs_audio_pick">Library</button>
      <button type="button" class="button-link" id="bs_audio_clear">Clear</button>
      <input type="file" id="bs_audio_file" class="bs-media-file" accept=".mp3,audio/mpeg,audio/mp3" />
    </div>
    <p class="description">Upload or pick an MP3 preview. WAV and other masters are not allowed here.</p>
    <p class="bs-media-error" id="bs_audio_error" role="alert">Choose an MP3 preview file. WAV and other masters are not allowed here.</p>
    <p class="bs-media-status" id="bs_audio_status" aria-live="polite"></p>
  </div>
  <div class="bs-field" style="grid-column: 1 / -1;">
    <label for="bs_cover_url">Cover Art (optional, overrides featured image)</label>
    <div class="bs-media-row">
      <input id="bs_cover_url" type="text" name="bs_cover_url" value="{cover_url}" placeholder="/wp-content/uploads/…/cover.jpg" />
      <button type="button" class="button button-primary" id="bs_cover_upload">Upload Image</button>
      <button type="button" class="button" id="bs_cover_pick">Library</button>
      <button type="button" class="button-link" id="bs_cover_clear">Clear</button>
      <input type="file" id="bs_cover_file" class="bs-media-file" accept="image/jpeg,image/png,image/webp,image/gif,.jpg,.jpeg,.png,.webp,.gif" />
    </div>
    <p class="description">Upload or pick a JPG, PNG, WebP, or GIF. Paste a same-site image URL only if you must.</p>
    <p class="bs-media-error" id="bs_cover_error" role="alert">Choose a JPG, PNG, WebP, or GIF cover image.</p>
    <p class="bs-media-status" id="bs_cover_status" aria-live="polite"></p>
    <img id="bs_cover_preview" class="bs-cover-preview" alt="" {cover_preview_attrs} />
  </div>
  <div class="bs-field">
    <label for="bs_bpm">BPM</label>
    <input id="bs_bpm" type="number" name="bs_bpm" value="{bpm}" placeholder="140" min="40" max="260" />
  </div>
  <div class="bs-field">
    <label for="bs_key">Musical Key</label>
    <input id="bs_key" type="text" name="bs_key" value="{musical_key}" placeholder="Am" />
  </div>
  <div class="bs-field">
    <label for="bs_genre">Genre</label>
    <input id="bs_genre" type="text" name="bs_genre" value="{genre}" placeholder="Trap" />
  </div>
  <div class="bs-field">
    <label for="bs_mood">Mood</label>
    <input id="bs_mood" type="text" name="bs_mood" value="{mood}" placeholder="Dark" />
  </div>
  <div class="bs-field">
    <label for="bs_duration">Duration</label>
    <input id="bs_duration" type="text" name="bs_duration" value="{duration}" placeholder="2:48" />
    <p class="description">Set automatically from the preview MP3 when you upload or select one.</p>
  </div>
  <div class="bs-field">
    <label for="bs_producer">Producer</label>
    <input id="bs_producer" type="text" name="bs_producer" value="{producer}" placeholder="Northline" />
  </div>
</div>
<div class="bs-section">
  <h4>License Prices (leave empty to use store defaults)</h4>
  <div class="bs-grid">
    <div class="bs-field">
      <label for="bs_price_mp3">MP3 Lease ($)</label>
      <input id="bs_price_mp3" type="text" name="bs_price_mp3" value="{p_mp3}" placeholder="29.99" />
    </div>
    <div class="bs-field">
      <label for="bs_price_wav">WAV Lease ($)</label>
      <input id="bs_price_wav" type="text" name="bs_price_wav" value="{p_wav}" placeholder="49.99" />
    </div>
    <div class="bs-field">
      <label for="bs_price_stems">Trackout Stems ($)</label>
      <input id="bs_price_stems" type="text" name="bs_price_stems" value="{p_stems}" placeholder="149.99" />
    </div>
    <div class="bs-field">
      <label for="bs_price_exclusive">Exclusive Rights ($)</label>
      <input id="bs_price_exclusive" type="text" name="bs_price_exclusive" value="{p_excl}" placeholder="499.00" />
    </div>
  </div>
</div>
<div class="bs-section">
  <h4>License Deliverable Files</h4>
  <p class="description">Set the buyer download for each license. When a field is empty, the order receipt uses the preview MP3. Use WAV or ZIP masters for paid tiers.</p>
  <div class="bs-field" style="grid-column: 1 / -1; margin-top: 10px;">
    <label for="bs_file_mp3">MP3 Lease file</label>
    <div class="bs-media-row">
      <input id="bs_file_mp3" type="text" name="bs_file_mp3" value="{f_mp3}" placeholder="/wp-content/uploads/…/untagged.mp3" />
      <button type="button" class="button button-primary" data-bs-delivery-upload="mp3">Upload</button>
      <button type="button" class="button" data-bs-delivery-pick="mp3">Library</button>
      <button type="button" class="button-link" data-bs-delivery-clear="mp3">Clear</button>
      <input type="hidden" id="bs_file_mp3_cleared" name="bs_file_mp3_cleared" value="0" />
      <input type="file" id="bs_file_mp3_input" class="bs-media-file" accept=".mp3,audio/mpeg,audio/mp3" data-bs-delivery-file="mp3" />
    </div>
  </div>
  <div class="bs-field" style="grid-column: 1 / -1; margin-top: 10px;">
    <label for="bs_file_wav">WAV Lease file</label>
    <div class="bs-media-row">
      <input id="bs_file_wav" type="text" name="bs_file_wav" value="{f_wav}" placeholder="/wp-content/uploads/…/master.wav" />
      <button type="button" class="button button-primary" data-bs-delivery-upload="wav">Upload</button>
      <button type="button" class="button" data-bs-delivery-pick="wav">Library</button>
      <button type="button" class="button-link" data-bs-delivery-clear="wav">Clear</button>
      <input type="hidden" id="bs_file_wav_cleared" name="bs_file_wav_cleared" value="0" />
      <input type="file" id="bs_file_wav_input" class="bs-media-file" accept=".wav,.mp3,audio/wav,audio/x-wav,audio/mpeg" data-bs-delivery-file="wav" />
    </div>
  </div>
  <div class="bs-field" style="grid-column: 1 / -1; margin-top: 10px;">
    <label for="bs_file_stems">Trackout Stems file</label>
    <div class="bs-media-row">
      <input id="bs_file_stems" type="text" name="bs_file_stems" value="{f_stems}" placeholder="/wp-content/uploads/…/stems.zip" />
      <button type="button" class="button button-primary" data-bs-delivery-upload="stems">Upload</button>
      <button type="button" class="button" data-bs-delivery-pick="stems">Library</button>
      <button type="button" class="button-link" data-bs-delivery-clear="stems">Clear</button>
      <input type="hidden" id="bs_file_stems_cleared" name="bs_file_stems_cleared" value="0" />
      <input type="file" id="bs_file_stems_input" class="bs-media-file" accept=".zip,.wav,application/zip,audio/wav" data-bs-delivery-file="stems" />
    </div>
  </div>
  <div class="bs-field" style="grid-column: 1 / -1; margin-top: 10px;">
    <label for="bs_file_exclusive">Exclusive Rights file</label>
    <div class="bs-media-row">
      <input id="bs_file_exclusive" type="text" name="bs_file_exclusive" value="{f_excl}" placeholder="/wp-content/uploads/…/exclusive.zip" />
      <button type="button" class="button button-primary" data-bs-delivery-upload="exclusive">Upload</button>
      <button type="button" class="button" data-bs-delivery-pick="exclusive">Library</button>
      <button type="button" class="button-link" data-bs-delivery-clear="exclusive">Clear</button>
      <input type="hidden" id="bs_file_exclusive_cleared" name="bs_file_exclusive_cleared" value="0" />
      <input type="file" id="bs_file_exclusive_input" class="bs-media-file" accept=".zip,.wav,.mp3,application/zip,audio/wav,audio/mpeg" data-bs-delivery-file="exclusive" />
    </div>
  </div>
</div>
<script>
(function () {{
  if (window.beatstoreWprsMediaBound) return;
  window.beatstoreWprsMediaBound = true;

  var root = document.querySelector('.beatstore-wprs-metabox');
  var postId = root ? String(root.getAttribute('data-post-id') || '0') : '0';
  var mediaNonce = root ? String(root.getAttribute('data-media-nonce') || '') : '';

  var MP3_MIMES = {{
    'audio/mpeg': 1, 'audio/mp3': 1, 'audio/mpeg3': 1, 'audio/x-mpeg': 1,
    'audio/x-mpeg-3': 1, 'audio/x-mp3': 1, 'audio/mpg': 1,
    'application/mp3': 1, 'application/x-mp3': 1
  }};
  var IMAGE_MIMES = {{
    'image/jpeg': 1, 'image/jpg': 1, 'image/pjpeg': 1,
    'image/png': 1, 'image/webp': 1, 'image/gif': 1
  }};

  function isMp3Attachment(att) {{
    if (!att) return false;
    var mime = String(att.mime || att.mime_type || '').toLowerCase();
    if (MP3_MIMES[mime]) return true;
    var blob = [att.filename, att.name, att.title, att.url, att.subtype]
      .join(' ').toLowerCase();
    return /\.mp3(\?|#|$)/.test(blob) || /(^|\s)mp3(\s|$)/.test(blob);
  }}

  function isImageAttachment(att) {{
    if (!att) return false;
    var mime = String(att.mime || att.mime_type || '').toLowerCase();
    if (IMAGE_MIMES[mime] || mime.indexOf('image/') === 0) return true;
    var blob = [att.filename, att.name, att.title, att.url, att.subtype]
      .join(' ').toLowerCase();
    return /\.(jpe?g|png|webp|gif)(\?|#|$)/.test(blob);
  }}

  function isMp3File(file) {{
    if (!file) return false;
    var mime = String(file.type || '').toLowerCase();
    if (MP3_MIMES[mime]) return true;
    return /\.mp3$/i.test(String(file.name || ''));
  }}

  function isImageFile(file) {{
    if (!file) return false;
    var mime = String(file.type || '').toLowerCase();
    if (IMAGE_MIMES[mime]) return true;
    return /\.(jpe?g|png|webp|gif)$/i.test(String(file.name || ''));
  }}

  function formatDurationSeconds(seconds) {{
    if (!isFinite(seconds) || seconds < 0) return '';
    var total = Math.round(seconds);
    var m = Math.floor(total / 60);
    var s = total % 60;
    return m + ':' + (s < 10 ? '0' : '') + s;
  }}

  function setDurationValue(text) {{
    var cleaned = String(text || '').trim();
    if (!cleaned) return;
    var input = document.getElementById('bs_duration');
    if (!input) return;
    input.value = cleaned;
    syncBeatstoreToEditor();
  }}

  function fillDurationFromUrl(url) {{
    if (!url) return;
    try {{
      var probe = new Audio();
      probe.preload = 'metadata';
      probe.addEventListener('loadedmetadata', function () {{
        setDurationValue(formatDurationSeconds(probe.duration));
      }});
      probe.src = url;
    }} catch (err) {{}}
  }}

  function fillDurationFromAttachment(att) {{
    if (!att) return;
    if (att.fileLength && /^\d+:\d{{1,2}}$/.test(String(att.fileLength).trim())) {{
      setDurationValue(att.fileLength);
      return;
    }}
    if (att.meta) {{
      if (att.meta.length_formatted) {{
        setDurationValue(att.meta.length_formatted);
        return;
      }}
      if (att.meta.length != null && att.meta.length !== '') {{
        var n = Number(att.meta.length);
        if (isFinite(n) && n > 0) {{
          setDurationValue(formatDurationSeconds(n));
          return;
        }}
      }}
    }}
    fillDurationFromUrl(att.url || '');
  }}

  function deliveryFieldId(tier) {{
    return 'bs_file_' + tier;
  }}

  function setDeliveryCleared(tier, on) {{
    var el = document.getElementById(deliveryFieldId(tier) + '_cleared');
    if (el) el.value = on ? '1' : '0';
  }}

  function setDeliveryUrl(tier, url) {{
    var input = document.getElementById(deliveryFieldId(tier));
    if (input) input.value = url || '';
    setDeliveryCleared(tier, false);
    syncBeatstoreToEditor();
  }}

  function setError(id, on) {{
    var el = document.getElementById(id);
    if (el) el.classList.toggle('is-visible', !!on);
  }}

  function setStatus(id, text) {{
    var el = document.getElementById(id);
    if (!el) return;
    el.textContent = text || '';
    el.classList.toggle('is-visible', !!text);
  }}

  function setCoverPreview(url) {{
    var img = document.getElementById('bs_cover_preview');
    if (!img) return;
    if (url) {{
      img.src = url;
      img.removeAttribute('hidden');
    }} else {{
      img.removeAttribute('src');
      img.setAttribute('hidden', 'hidden');
    }}
  }}

  function setCleared(kind, on) {{
    var el = document.getElementById(kind === 'cover' ? 'bs_cover_cleared' : 'bs_audio_cleared');
    if (el) el.value = on ? '1' : '0';
  }}

  function val(id) {{
    var el = document.getElementById(id);
    return el ? String(el.value || '') : '';
  }}

  function checked(id) {{
    var el = document.getElementById(id);
    if (el && el.type === 'checkbox') return !!el.checked;
    var named = document.querySelector('[name=\"' + id + '\"]');
    return !!(named && named.checked);
  }}

  function syncBeatstoreToEditor() {{
    if (typeof wp === 'undefined' || !wp.data || !wp.data.dispatch) return;
    try {{
      var payload = {{
        is_beat: checked('bs_is_beat') || !!val('bs_audio_url').trim(),
        audio_url: val('bs_audio_url'),
        cover_url: val('bs_cover_url'),
        bpm: val('bs_bpm'),
        key: val('bs_key'),
        genre: val('bs_genre'),
        mood: val('bs_mood'),
        producer: val('bs_producer'),
        duration: val('bs_duration'),
        price_mp3: val('bs_price_mp3'),
        price_wav: val('bs_price_wav'),
        price_stems: val('bs_price_stems'),
        price_exclusive: val('bs_price_exclusive'),
        file_mp3: val('bs_file_mp3'),
        file_wav: val('bs_file_wav'),
        file_stems: val('bs_file_stems'),
        file_exclusive: val('bs_file_exclusive'),
        free_download: checked('bs_free_download'),
        featured: checked('bs_featured')
      }};
      wp.data.dispatch('core/editor').editPost({{ beatstore: payload }});
    }} catch (err) {{}}
  }}

  function openPicker(opts) {{
    if (typeof wp === 'undefined' || !wp.media) {{
      window.alert('Media library is not available on this screen. Use Upload instead.');
      return;
    }}
    var frame = wp.media({{
      title: opts.title,
      button: {{ text: opts.button }},
      library: opts.library || {{}},
      multiple: false
    }});
    frame.on('select', function () {{
      var att = frame.state().get('selection').first().toJSON();
      if (opts.onSelect) opts.onSelect(att);
    }});
    frame.open();
  }}

  function uploadFile(file, onOk, onFail) {{
    if (!mediaNonce) {{
      onFail('Upload is not available (missing media nonce).');
      return;
    }}
    var body = new FormData();
    body.append('async-upload', file, file.name);
    body.append('name', file.name);
    body.append('action', 'upload-attachment');
    body.append('_wpnonce', mediaNonce);
    body.append('post_id', postId);
    fetch('/wp-admin/async-upload.php', {{
      method: 'POST',
      credentials: 'same-origin',
      body: body
    }}).then(function (res) {{
      return res.text().then(function (text) {{
        var parsed = null;
        try {{ parsed = JSON.parse(text); }} catch (err) {{ parsed = null; }}
        if (!res.ok || !parsed || !parsed.success || !parsed.data) {{
          var msg = 'Upload failed.';
          if (parsed && parsed.data && parsed.data.message) {{
            msg = parsed.data.message;
          }} else if (parsed && parsed.code === 'wprs_not_implemented') {{
            msg = 'WPRS could not analyze this media file. Try another encode, or rebuild with the BeatStore getID3 soft-fail patch.';
          }} else if (res.status) {{
            msg = 'Upload failed (HTTP ' + res.status + ').';
          }}
          throw new Error(msg);
        }}
        return parsed.data;
      }});
    }}).then(onOk).catch(function (err) {{
      onFail(err && err.message ? err.message : 'Upload failed.');
    }});
  }}

  document.addEventListener('click', function (e) {{
    var t = e.target;
    if (!(t instanceof Element)) return;

    if (t.closest('#bs_audio_upload')) {{
      e.preventDefault();
      var audioFile = document.getElementById('bs_audio_file');
      if (audioFile) audioFile.click();
      return;
    }}

    if (t.closest('#bs_audio_pick')) {{
      e.preventDefault();
      openPicker({{
        title: 'Select preview MP3',
        button: 'Use MP3',
        library: {{ type: ['audio/mpeg', 'audio/mp3', 'audio/mpeg3', 'audio/x-mpeg', 'audio/x-mp3'] }},
        onSelect: function (att) {{
          if (!isMp3Attachment(att)) {{
            setError('bs_audio_error', true);
            return;
          }}
          setError('bs_audio_error', false);
          setCleared('audio', false);
          var input = document.getElementById('bs_audio_url');
          if (input) input.value = att.url || '';
          fillDurationFromAttachment(att);
          syncBeatstoreToEditor();
        }}
      }});
      return;
    }}

    if (t.closest('#bs_audio_clear')) {{
      e.preventDefault();
      var audio = document.getElementById('bs_audio_url');
      if (audio) audio.value = '';
      setCleared('audio', true);
      setError('bs_audio_error', false);
      setStatus('bs_audio_status', '');
      syncBeatstoreToEditor();
      return;
    }}

    var deliveryUpload = t.closest('[data-bs-delivery-upload]');
    if (deliveryUpload) {{
      e.preventDefault();
      var uploadTier = deliveryUpload.getAttribute('data-bs-delivery-upload');
      var fileInput = document.querySelector('[data-bs-delivery-file=\"' + uploadTier + '\"]');
      if (fileInput) fileInput.click();
      return;
    }}

    var deliveryPick = t.closest('[data-bs-delivery-pick]');
    if (deliveryPick) {{
      e.preventDefault();
      var pickTier = deliveryPick.getAttribute('data-bs-delivery-pick');
      openPicker({{
        title: 'Select deliverable file',
        button: 'Use file',
        library: {{}},
        onSelect: function (att) {{
          setDeliveryUrl(pickTier, att && att.url ? att.url : '');
        }}
      }});
      return;
    }}

    var deliveryClear = t.closest('[data-bs-delivery-clear]');
    if (deliveryClear) {{
      e.preventDefault();
      var clearTier = deliveryClear.getAttribute('data-bs-delivery-clear');
      var clearInput = document.getElementById(deliveryFieldId(clearTier));
      if (clearInput) clearInput.value = '';
      setDeliveryCleared(clearTier, true);
      syncBeatstoreToEditor();
      return;
    }}

    if (t.closest('#bs_cover_upload')) {{
      e.preventDefault();
      var coverFile = document.getElementById('bs_cover_file');
      if (coverFile) coverFile.click();
      return;
    }}

    if (t.closest('#bs_cover_pick')) {{
      e.preventDefault();
      openPicker({{
        title: 'Select cover art',
        button: 'Use image',
        library: {{ type: 'image' }},
        onSelect: function (att) {{
          if (!isImageAttachment(att)) {{
            setError('bs_cover_error', true);
            return;
          }}
          setError('bs_cover_error', false);
          setCleared('cover', false);
          var input = document.getElementById('bs_cover_url');
          var url = att.url || '';
          if (input) input.value = url;
          setCoverPreview(url);
          syncBeatstoreToEditor();
        }}
      }});
      return;
    }}

    if (t.closest('#bs_cover_clear')) {{
      e.preventDefault();
      var cover = document.getElementById('bs_cover_url');
      if (cover) cover.value = '';
      setCleared('cover', true);
      setError('bs_cover_error', false);
      setStatus('bs_cover_status', '');
      setCoverPreview('');
      syncBeatstoreToEditor();
    }}
  }});

  document.addEventListener('input', function (e) {{
    var t = e.target;
    if (!(t instanceof Element)) return;
    if (!t.closest('.beatstore-wprs-metabox')) return;
    if (t.id === 'bs_audio_url' || t.id === 'bs_cover_url') {{
      setCleared(t.id === 'bs_cover_url' ? 'cover' : 'audio', false);
    }}
    if (t.id && t.id.indexOf('bs_file_') === 0 && t.id.indexOf('_cleared') === -1) {{
      var tierFromId = t.id.replace('bs_file_', '');
      setDeliveryCleared(tierFromId, false);
    }}
    syncBeatstoreToEditor();
  }});

  document.addEventListener('change', function (e) {{
    var t = e.target;
    if (!(t instanceof HTMLInputElement)) return;
    if (!t.closest('.beatstore-wprs-metabox')) return;

    if (t.type === 'file') {{
      if (t.id === 'bs_audio_file') {{
        var aFile = t.files && t.files[0];
        t.value = '';
        if (!aFile) return;
        if (!isMp3File(aFile)) {{
          setError('bs_audio_error', true);
          setStatus('bs_audio_status', '');
          return;
        }}
        setError('bs_audio_error', false);
        setStatus('bs_audio_status', 'Uploading MP3…');
        uploadFile(aFile, function (att) {{
          if (!isMp3Attachment(att)) {{
            setError('bs_audio_error', true);
            setStatus('bs_audio_status', '');
            return;
          }}
          setCleared('audio', false);
          var input = document.getElementById('bs_audio_url');
          if (input) input.value = att.url || '';
          fillDurationFromAttachment(att);
          setStatus('bs_audio_status', 'MP3 uploaded. Click Update/Publish to keep it.');
          syncBeatstoreToEditor();
        }}, function (msg) {{
          setError('bs_audio_error', true);
          setStatus('bs_audio_status', msg);
        }});
        return;
      }}

      if (t.id === 'bs_cover_file') {{
        var cFile = t.files && t.files[0];
        t.value = '';
        if (!cFile) return;
        if (!isImageFile(cFile)) {{
          setError('bs_cover_error', true);
          setStatus('bs_cover_status', '');
          return;
        }}
        setError('bs_cover_error', false);
        setStatus('bs_cover_status', 'Uploading image…');
        uploadFile(cFile, function (att) {{
          if (!isImageAttachment(att)) {{
            setError('bs_cover_error', true);
            setStatus('bs_cover_status', '');
            return;
          }}
          setCleared('cover', false);
          var input = document.getElementById('bs_cover_url');
          var url = att.url || '';
          if (input) input.value = url;
          setCoverPreview(url);
          setStatus('bs_cover_status', 'Cover uploaded. Click Update/Publish to keep it.');
          syncBeatstoreToEditor();
        }}, function (msg) {{
          setError('bs_cover_error', true);
          setStatus('bs_cover_status', msg);
        }});
        return;
      }}

      var deliveryTier = t.getAttribute('data-bs-delivery-file');
      if (deliveryTier) {{
        var dFile = t.files && t.files[0];
        t.value = '';
        if (!dFile) return;
        uploadFile(dFile, function (att) {{
          setDeliveryUrl(deliveryTier, att && att.url ? att.url : '');
        }}, function (msg) {{
          window.alert(msg || 'Upload failed.');
        }});
      }}
      return;
    }}

    if (t.id === 'bs_audio_url' || t.id === 'bs_cover_url') {{
      setCleared(t.id === 'bs_cover_url' ? 'cover' : 'audio', false);
    }}
    if (t.id && t.id.indexOf('bs_file_') === 0 && t.id.indexOf('_cleared') === -1) {{
      setDeliveryCleared(t.id.replace('bs_file_', ''), false);
    }}
    syncBeatstoreToEditor();
  }});

  syncBeatstoreToEditor();
  if (val('bs_audio_url').trim() && !val('bs_duration').trim()) {{
    fillDurationFromUrl(val('bs_audio_url').trim());
  }}
}})();
</script>
</div>"#,
        post_id = post.id,
        cover_preview_attrs = if meta.cover_url.trim().is_empty() {
            "hidden".to_string()
        } else {
            format!(r#"src="{}""#, safe_attr(cx, meta.cover_url.trim()))
        },
        is_beat = checked(meta.is_beat),
        featured = checked(meta.featured),
        free = checked(meta.free_download),
    )
}

fn handle_save_post<C: BeatStoreContext>(
    cx: &mut C,
    post_id: i64,
    post_data: &PhpArray,
) -> Result<(), String> {
    if post_id <= 0 || !cx.host_current_user_can("edit_posts") {
        return Ok(());
    }
    let Some(nonce) = arr_str(post_data, "beatstore_wprs_nonce") else {
        return Ok(());
    };
    if !cx.host_verify_nonce(&nonce, &nonce_action(post_id)) {
        return Ok(());
    }

    let existing = read_beat_meta(cx, post_id);
    // Block editor meta-box-loader often POSTs empty media fields even when the
    // visible inputs were filled. Keep existing media unless Clear was clicked
    // or a non-empty URL was submitted.
    let audio_url = resolve_media_field(
        post_data,
        "bs_audio_url",
        "bs_audio_cleared",
        &existing.audio_url,
        sanitize_preview_audio_url,
    );
    let cover_url = resolve_media_field(
        post_data,
        "bs_cover_url",
        "bs_cover_cleared",
        &existing.cover_url,
        sanitize_cover_image_url,
    );
    let file_mp3 = resolve_media_field(
        post_data,
        "bs_file_mp3",
        "bs_file_mp3_cleared",
        &existing.file_mp3,
        sanitize_delivery_file_url,
    );
    let file_wav = resolve_media_field(
        post_data,
        "bs_file_wav",
        "bs_file_wav_cleared",
        &existing.file_wav,
        sanitize_delivery_file_url,
    );
    let file_stems = resolve_media_field(
        post_data,
        "bs_file_stems",
        "bs_file_stems_cleared",
        &existing.file_stems,
        sanitize_delivery_file_url,
    );
    let file_exclusive = resolve_media_field(
        post_data,
        "bs_file_exclusive",
        "bs_file_exclusive_cleared",
        &existing.file_exclusive,
        sanitize_delivery_file_url,
    );
    let is_beat = arr_str(post_data, "bs_is_beat")
        .as_deref()
        .is_some_and(is_truthy)
        || !audio_url.trim().is_empty();

    let meta = BeatMeta {
        is_beat,
        audio_url,
        bpm: arr_str(post_data, "bs_bpm").unwrap_or_default(),
        musical_key: arr_str(post_data, "bs_key").unwrap_or_default(),
        genre: arr_str(post_data, "bs_genre").unwrap_or_default(),
        mood: arr_str(post_data, "bs_mood").unwrap_or_default(),
        producer: arr_str(post_data, "bs_producer").unwrap_or_default(),
        duration: arr_str(post_data, "bs_duration").unwrap_or_default(),
        cover_url,
        price_mp3: arr_str(post_data, "bs_price_mp3").unwrap_or_default(),
        price_wav: arr_str(post_data, "bs_price_wav").unwrap_or_default(),
        price_stems: arr_str(post_data, "bs_price_stems").unwrap_or_default(),
        price_exclusive: arr_str(post_data, "bs_price_exclusive").unwrap_or_default(),
        file_mp3,
        file_wav,
        file_stems,
        file_exclusive,
        free_download: arr_str(post_data, "bs_free_download")
            .as_deref()
            .is_some_and(is_truthy),
        featured: arr_str(post_data, "bs_featured")
            .as_deref()
            .is_some_and(is_truthy),
        plays: existing.plays,
        sold_exclusive: existing.sold_exclusive,
    };

    write_beat_meta(cx, post_id, &meta)
}

fn resolve_media_field(
    post_data: &PhpArray,
    field: &str,
    cleared_field: &str,
    existing: &str,
    sanitize: fn(&str) -> String,
) -> String {
    if arr_str(post_data, cleared_field)
        .as_deref()
        .is_some_and(is_truthy)
    {
        return String::new();
    }
    let Some(raw) = arr_str(post_data, field) else {
        return existing.to_owned();
    };
    let cleaned = sanitize(&raw);
    if cleaned.is_empty() {
        // Empty submit without Clear: keep prior value (block-editor wipe guard).
        existing.to_owned()
    } else {
        cleaned
    }
}

fn arr_str(arr: &PhpArray, name: &str) -> Option<String> {
    match arr.get(&Key::from_bytes(name.as_bytes().to_vec())) {
        Some(PhpValue::String(b)) => Some(String::from_utf8_lossy(b).into_owned()),
        Some(PhpValue::Int(i)) => Some(i.to_string()),
        Some(PhpValue::Float(f)) => Some(f.to_string()),
        _ => None,
    }
}

pub(crate) fn sanitize_media_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("javascript:")
        || lower.starts_with("data:")
        || lower.starts_with("vbscript:")
    {
        return String::new();
    }
    trimmed.to_owned()
}

/// Preview audio must be empty or look like an MP3 URL/path (players expect MP3).
pub(crate) fn sanitize_preview_audio_url(raw: &str) -> String {
    let cleaned = sanitize_media_url(raw);
    if cleaned.is_empty() {
        return cleaned;
    }
    let path = cleaned.split(['?', '#']).next().unwrap_or(cleaned.as_str());
    if path.to_ascii_lowercase().ends_with(".mp3") {
        cleaned
    } else {
        String::new()
    }
}

/// Cover art must be empty or look like a common image URL/path.
pub(crate) fn sanitize_cover_image_url(raw: &str) -> String {
    let cleaned = sanitize_media_url(raw);
    if cleaned.is_empty() {
        return cleaned;
    }
    let path = cleaned.split(['?', '#']).next().unwrap_or(cleaned.as_str());
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".png")
        || lower.ends_with(".webp")
        || lower.ends_with(".gif")
    {
        cleaned
    } else {
        String::new()
    }
}

/// Buyer deliverable: audio, archive, or other upload URL/path.
pub(crate) fn sanitize_delivery_file_url(raw: &str) -> String {
    let cleaned = sanitize_media_url(raw);
    if cleaned.is_empty() {
        return cleaned;
    }
    let path = cleaned.split(['?', '#']).next().unwrap_or(cleaned.as_str());
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".mp3")
        || lower.ends_with(".wav")
        || lower.ends_with(".flac")
        || lower.ends_with(".aiff")
        || lower.ends_with(".aif")
        || lower.ends_with(".zip")
        || lower.ends_with(".rar")
        || lower.ends_with(".7z")
        || lower.ends_with(".tar")
        || lower.ends_with(".gz")
    {
        cleaned
    } else {
        String::new()
    }
}
