# AI culling helper: what local models could do

Research notes from December 2026. Nothing here is implemented. Model
numbers, licenses and crate versions age quickly, so re-check them before
building on them.

## What merle already provides

- **Full-size embedded preview.** `MerleImage::open` in
  `crates/merle-photo/src/lib.rs` returns the full-size embedded JPEG (CR2:
  IFD0; CR3: the `PreviewBig` track in the pinned rawler). Good for 100 %
  crops, but expensive to decode.
- **Ratings in XMP.** `merle-cull` stores `xmp:Rating`, including Rejected
  (`-1`), in sidecars named like `IMG_0001.CR3.xmp`
  (`crates/merle-cull/src/sidecar.rs`).
- **Planned, in the docs only so far:** AF points from the maker notes, and
  the tournament mode in `merle-cull`.

## Comparison

Besides usefulness, accuracy, training and compute, the table lists the
download size, what each use case builds on, and which genre it suits best.

| # | Use case | Useful | Accuracy (realistic¹) | Training | CPU per photo² · download | Builds on | Best for |
|---|---|---|---|---|---|---|---|
| 1 | Exposure & junk frames *(no ML)* | ●●○○○ | Exact as a measurement; "is it bad?" medium | None | <5 ms · – | – | All |
| 2 | Sharpness at the AF point *(classic, no ML)* | ●●●●○ | Good for ranking inside a burst; poor as a yes/no | None (tune thresholds) | 1–5 ms · – | AF points | Action, wildlife |
| 3 | Burst / similar-photo grouping | ●●●●● | >95 % on real bursts (est.); where a group ends is taste | None | hash ~1 ms, embedding 10–100 ms · 0–350 MB | Timestamps | All |
| 4 | Subject detection *(enabler)* | ●●○○○ on its own | 41–48 COCO AP (nano models); large subjects almost always found | None for COCO classes; custom classes hard | 40–150 ms · 10–120 MB | – | Wildlife, people, sport |
| 5 | Subject / eye focus & motion blur | ●●●●● | High for clear misses; medium for "slightly soft" | None → medium (blur classifier); animal eyes hard | +5–30 ms on top of 4 · 0–20 MB | 2, 4 (6 for human eyes) | Wildlife, sport, portraits |
| 6 | Closed eyes / blink | ●●●●● | ~95 % on clear frontal faces; poor on small or side-on faces | None | 5–20 ms + ~5 ms per face · 1–5 MB | Face detector | People, events |
| 7 | Expression & gaze | ●●○○○ | Smile ~85–90 %; emotion 60–75 % | None | ≈0 extra after 6 | 6 | Portraits, groups |
| 8 | Technical quality score (NR-IQA) | ●●○○○ | SRCC 0.85–0.93 on its own benchmarks; lower on camera previews | None; fine-tuning needs human-rated sets | 0.1–1 s · 100–600 MB | – | All |
| 9 | Generic aesthetic score | ●●○○○ | SRCC 0.6–0.8 against crowd ratings; ≈ random inside a burst | None | ≈0 on the shared embedding · <5 MB | Embedding from 3 | Picking highlights |
| 10 | Personal taste model | ●●●●● (potential) | Unknown until backtested (guess: AUC 0.7–0.85) | Training is cheap (seconds on CPU); getting the data is hard | ≈0 · <1 MB | Rated history + 2/3/5/6 | All |
| 11 | Composition checks | ●●○○○ | "Touches the edge" is exact; "is it bad?" low | None | ≈0 after 4; tilt 5–20 ms | 4 | Birds in flight, sport |
| 12 | Text search & auto-tags | ●●○○○ | Broad concepts high; species medium | None | ≈0 per photo, 10–30 ms per search · +100–450 MB | Embedding from 3 | Big shoots, keywords |
| 13 | Local vision-language model as judge | ●○○○○ | Poor at sharpness/quality; makes up reasons | None (prompting) | 1–30 s · 0.5–4 GB | – | Captions |

¹ Rough estimate for camera previews, from published benchmarks plus the gap
between their test photos and this material. Not measured.

² Modern laptop CPU with an ONNX-Runtime-class runtime, **not counting**
decoding the full-size preview (~0.1–0.3 s per 20–33 MP JPEG, est.). That
decode costs more than rows 1, 3 and 6 together.

**Reference point:** Lightroom already ships rows 5 and 6 as "Assisted
Culling": an eyes-open check, subject and eye sharpness sliders from 0 to 100,
and a check of each person in group shots. Its Auto Stack covers row 3. In
both, the photographer still makes the final call.

## How the pieces build on each other

```text
full-res preview ─┬─ histogram ──────────────► 1 exposure/junk
                  ├─ AF-point crop ──────────► 2 sharpness@AF ───┐
                  ├─ embedding (1×/photo) ─┬─► 3 grouping ───────┤
                  │                        ├─► 9 aesthetic       │
                  │                        └─► 12 search/tags    ├─► 10 taste model ─► flag · sort · seed tournament
                  ├─ subject detector ─────┬─► 5 subject focus ──┤
                  │                        └─► 11 cut-off        │
                  └─ face det + landmarks ─┬─► 6 blink ──────────┤
                                           └─► 7 smile/gaze ─────┘
XMP ratings + tournament results ────────────► labels for 10 · test set for all rows
```

## Use cases

Each use case has a short summary followed by pros and cons.

### 1 · Exposure & junk frames (no ML)

- Histogram of the preview: how much is blown out or crushed, and the average
  brightness.
- Accidental shots (lens cap on, ground, inside a pocket) show up as nearly
  uniform frames.
- The embedded JPEG is the camera's rendering and often clips earlier than
  the RAW, so it over-reports clipping.
- Deliberately bright, dark or silhouette shots look "wrong" by the numbers.

**Pro**

- Free, instant, always gives the same answer, and easy to explain ("3 %
  highlights clipped").
- Catches accidental shutter presses.

**Contra**

- Little value with modern cameras and RAW headroom.
- Flags deliberate exposure choices.

### 2 · Sharpness at the AF point (classic, no ML)

- Crop the full-size preview around the AF point and measure sharpness
  (Laplacian variance or gradient energy).
- Works for comparing frames within a burst. A fixed threshold doesn't: sharp
  feathers score far higher than a sharp sky.
- In-camera sharpening and high-ISO noise inflate the score.
- Blind in the worst case: if the AF point landed on a branch in front of the
  bird, the frame reads as "sharp".

**Pro**

- No model, a few milliseconds, and the crop can be shown next to the score.
- Uses the AF data merle is meant to read anyway.
- The baseline any ML focus model has to beat.

**Contra**

- Does nothing without AF data (manual focus, adapted lenses, JPEG/PNG).
- Biased by texture and noise; doesn't know where the subject is.

### 3 · Burst / similar-photo grouping

- Culling happens per group ("best of 14") instead of per frame.
- Signals: gaps in capture time (including sub-seconds), a perceptual hash (no
  ML), or embeddings compared by similarity.
- Photos are already in time order, so only neighbours need comparing. No
  global clustering needed.
- DINOv2-style features (Apache-2.0) tell "same moment" apart from "same kind
  of scene" better than CLIP.
- Each group maps directly onto a tournament bracket.

**Pro**

- Biggest time saver with almost no risk, since it never rejects anything.
- No training, accurate, and rows 9, 10 and 12 reuse the embedding.

**Contra**

- Where a group ends is a matter of taste, so it needs split/merge or a
  threshold slider.
- Two camera bodies with unsynced clocks break grouping by time.

### 4 · Subject detection (enabler)

- Boxes for person, bird, animal or vehicle (the COCO classes). A
  salient-object model finds "the main thing" when none of those fit.
- Candidates: RF-DETR-N (Apache-2.0, 48 AP) and YOLO26n (AGPL-3.0, ~41 AP,
  ~39 ms on CPU with ONNX).
- Not a culling signal by itself. It powers rows 5 and 11, and lets the viewer
  zoom to the subject when there is no AF data.
- Hard case: small subjects (a bird filling 2 % of the frame) when the model
  only sees 384–640 px, which calls for tiling.

**Pro**

- Mature, pretrained, and runs on a CPU.
- Unlocks other rows plus a viewer feature.

**Contra**

- Coarse classes: no "eye" and no "bird head".
- License traps; adds 10–120 MB and 40–150 ms per photo.

### 5 · Subject / eye focus & motion blur

- The actual culling question: is the *subject*, ideally the eye, sharp? A
  blurry background is intentional.
- Step 1: row 2's measurement on the detected subject box. Step 2: a small
  blur classifier on subject crops, trained on artificially blurred crops plus
  real rejects.
- People: the eyes come free with row 6's landmarks. Birds and animals: eyes
  need a keypoint model; there are few open ones, so expect fine-tuning.
- Clear misses are easy. "Slightly soft vs tack sharp" at 100 % is hard even
  for commercial tools, so rank within the group rather than judge each frame
  alone.

**Pro**

- The most valuable signal for action and wildlife.
- Catches the "AF point was wrong" case that row 2 misses.

**Contra**

- Depends on row 4, plus keypoints for animal eyes.
- Slight softness stays unreliable, and artificial blur doesn't look exactly
  like real blur.

### 6 · Closed eyes / blink

- Face detector → facial landmarks → how open each eye is (eye aspect ratio,
  or MediaPipe's `eyeBlinkLeft`/`eyeBlinkRight` scores).
- Candidates: YuNet (MIT, tiny) for finding faces and MediaPipe Face
  Landmarker (Apache-2.0, 478 landmarks plus 52 expression scores). Avoid
  InsightFace weights, which are non-commercial only.
- In groups it works per face, which finds the best frame for each person
  across a burst.
- Common false "closed": looking down, laughing, sunglasses, side-on faces,
  tiny faces. It needs an "unsure" state.

**Pro**

- A solved problem: accurate, cheap, no training.
- Easy to explain by highlighting the face.

**Contra**

- People only.
- MediaPipe's own face detector only handles faces near the camera, so it
  needs pairing with YuNet. Its models ship as TFLite, which is awkward from
  Rust, and cost grows with the number of faces.

### 7 · Expression & gaze

- Smile, mouth caught mid-word, looking at the camera, head turned away.
- Nearly free from row 6's landmarks and expression scores (`mouthSmile*`,
  head pose).
- Emotion classifiers are weak on real-world photos; a simple smile /
  no-smile check is fine.
- Use it to break ties inside a group, never as a reason to reject.

**Pro**

- Almost free once row 6 exists.
- Helps with group shots ("everyone looking").

**Contra**

- Subjective: the serious portrait may be the keeper.
- Little use outside people photography.

### 8 · Technical quality score (NR-IQA)

- One score for noise, blur, exposure and compression (MUSIQ, TOPIQ,
  CLIP-IQA+, LIQE).
- Trained on phone and consumer photos, so camera previews all sit at the top
  of their scale, where they tell images apart least.
- Overlaps with rows 1, 2 and 5, but as an unexplained number.
- Many of the weights and datasets are licensed for research only.

**Pro**

- One number covering many defects, no training.
- Usable as a tie-breaker.

**Contra**

- Trained on different photos, and "why 0.42?" is not actionable.
- Heavy for what it adds; licensing.

### 9 · Generic aesthetic score

- Predicts crowd taste from a public dataset of photo-contest ratings (AVA):
  NIMA, aesthetic heads on LAION/SigLIP models, VILA.
- Just a tiny extra layer on the shared embedding, so practically free.
- Favours clichés (saturated colour, blurry backgrounds, sunsets) and can't
  separate near-identical frames.
- Good for "show me the highlights of the shoot", not for rejecting.

**Pro**

- Almost free once the embedding exists.
- A sensible starting guess for row 10 before it has learned anything.

**Contra**

- It isn't the photographer's taste.
- Useless inside a burst, and it nudges toward generic pictures.

### 10 · Personal taste model

- Learns from the photographer's own decisions: the rating history in XMP
  (merle, darktable or Lightroom) plus tournament results. "A beat B" is a
  cleaner signal than star ratings.
- A small model (logistic regression, gradient-boosted trees, or a pairwise
  ranking model) on top of the embedding, the features from rows 2, 5 and 6,
  and the photo's rank within its group.
- Retrains in seconds on a CPU after every session, entirely on the local
  machine.
- The hard part is the data: it needs hundreds to thousands of rated frames
  before it's useful, ratings aren't always consistent, deleted rejects mean
  lost negative examples, and taste changes over time.
- Nobody can say how accurate it is until it is backtested on past shoots.
  That backtest is the first thing to build.

**Pro**

- The only row that learns a personal style.
- Cheap to train and run, private, and fits with XMP and the tournament.

**Contra**

- The most moving parts: a feature cache, an evaluation harness, model
  versioning.
- Feedback loop: accepted picks become training data, so it learns from
  itself. Its scores are also hard to explain.

### 11 · Composition checks

- Subject box touching the frame edge (clipped wingtip or feet), a tilted
  horizon, a subject that's too small.
- Almost free once row 4 exists.
- Tilt and loose crops are fixable in editing, so they're weak reasons to
  reject.
- Scoring the rule of thirds is unreliable; skip it.

**Pro**

- The cut-off check is genuinely useful for birds in flight and sport.
- Cheap and easy to explain.

**Contra**

- Tight crops are often intentional.
- A box isn't the subject's outline: the box can touch the edge while nothing
  is actually cut off.

### 12 · Text search & auto-tags

- CLIP/SigLIP allow searching photos by text ("bird in flight", "group
  photo"). BioCLIP-style models can tag species.
- The image side can reuse row 3's embedding if row 3 uses a CLIP-family
  model; the text model adds 100–450 MB.
- Writing tags into XMP (`dc:subject`) would widen `merle-cull` beyond
  ratings.
- More a photo-library feature than a culling one.

**Pro**

- Works without training and gives flexible filters in huge shoots.

**Contra**

- Doesn't make keep/reject decisions.
- Download size, and scope creep.

### 13 · Local vision-language model as judge

- Ask a small model that reads images and text (SmolVLM, Moondream, Qwen-VL
  class, 0.25–4 B parameters) "is it sharp? eyes closed? why reject?".
- It only sees 384–768 px, so it can't judge sharpness at 100 %. These models
  are weak at fine image detail and give confident, made-up reasons.
- Seconds per photo on a CPU, and gigabytes of weights.
- The only real use is captions or alt text, or putting into words a decision
  the other rows already made.

**Pro**

- Answers free-form questions; one model covers many of them.

**Contra**

- Slow, heavy, and gives different answers to the same question.
- Weak at exactly what culling needs, and the download breaks the
  small-install story.

## Points that apply to every row

- **Decoding is the hidden cost.** The full-size preview is great for 100 %
  crops (rows 2, 5, 6), but most models only need 224–640 px. CR3 files also
  contain a 1620×1080 preview JPEG that the pinned rawler (`e3f7cde`) doesn't
  expose. The `preview_image` tracing span in `merle-photo` shows the real
  cost. Grouping needs one pass over every photo before culling starts, while
  the per-photo checks could run as the loader preloads each image.
- **Mistakes aren't equal.** Rejecting a keeper costs more than keeping a dud.
  So the AI should flag, sort and seed the tournament, and the photographer
  decides. The number to track is "keepers wrongly flagged".
- **Past culls are a free test set** for every row, as long as the ratings
  still exist and the rejects weren't deleted.
- **One embedding, many uses** (rows 3, 9, 10, 12). The key model choice is a
  DINOv2-style model (best grouping) or CLIP/SigLIP (adds text search).
- **Licenses vs the MPL/GPL split:** Ultralytics models are AGPL-3.0, a poor
  fit for the MPL libraries. InsightFace is non-commercial and DINOv3 has a
  custom license. Clean options: RF-DETR-N, DINOv2, SigLIP, YuNet, MediaPipe.
- **Crate boundary:** this belongs in a new analysis crate on top of
  `merle-photo`/`merle-loader`. `merle-cull` stays a leaf and only receives
  scores as plain data.
- **Runtime options:**
  - `ort`: ONNX Runtime, fastest on CPU, but a C++ dependency.
  - `tract`: pure Rust, CPU only.
  - `candle`: pure Rust.
  - `burn`: its wgpu backend is the same GPU stack merle-view uses; it imports
    ONNX by generating Rust code, and supports a limited set of operations.

## Suggested order

1. A backtest harness on the rated history: the measuring stick for every
   later step.
2. Row 3, grouping, which also seeds the tournament.
3. Row 2, sharpness at the AF point.
4. Row 6 or row 5, depending on the genre.
5. Row 10, once rows 2, 3, 5 and 6 exist to feed it.

Rows 9 and 12 only make sense as by-products of the embedding; skip 8 and 13.
Each step ships on its own, and the no-ML rows give the ML rows something to
beat.

## Open questions

1. **Main genre.** Birds/wildlife or people/events? This moves rows 5–7
   between top priority and irrelevant.
2. **Hardware and time budget.** CPU-only laptop? For 2,000 frames, is a
   2-minute first pass fine, 10 minutes, or overnight? Must results appear
   while culling has already started?
3. **What the AI may do.** Sort, flag, seed tournament brackets, or actually
   set Rejected? Should its scores go into the XMP files that Lightroom and
   darktable also read?
4. **Rated history.** How much exists (merle/darktable `IMG.CR3.xmp`,
   Lightroom's catalog or `IMG.xmp`), and are rejects deleted?
5. **Shipping the weights.** Bundled into the binary for winget/nix/cargo, or
   downloaded on first use? Is AGPL acceptable in the GPL binaries?
6. **Definition of done.** What would make the AI trustworthy enough that its
   rejects no longer need double-checking?

## Sources

- [Adobe: Assisted Culling (Lightroom Classic)](https://helpx.adobe.com/au/lightroom-classic/desktop/organize-photos-in-lightroom-classic/assisted-culling.html)
- [Adobe: AI-assisted culling (Lightroom)](https://www.adobe.com/learn/lightroom-cc/web/ai-assisted-culling-lightroom)
- [Ultralytics: YOLO26](https://docs.ultralytics.com/models/yolo26/)
- [Roboflow: YOLO26](https://blog.roboflow.com/yolo26/)
- [RF-DETR paper](https://arxiv.org/abs/2511.09554v1)
- [Roboflow: RF-DETR Nano/Small/Medium](https://roboflow.com/blog/rf-detr-nano-small-medium)
- [Meta: DINOv3 License](https://ai.meta.com/resources/models-and-libraries/dinov3-license)
- [MediaPipe Face Landmarker](https://developers.google.com/edge/mediapipe/solutions/vision/face_landmarker?hl=en)
- [burn-onnx](https://docs.rs/crate/burn-onnx/latest)
- [rawler `cr3.rs` at `e3f7cde`](https://github.com/dnglab/dnglab/blob/e3f7cde/rawler/src/decoders/cr3.rs)
