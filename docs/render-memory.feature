@spec
Feature: Render memory: a realistic set renders well under 16 GB
  Shane, 2026-11-26, as memguard's 24 GB cap killed the halcyon reel's shots one after another: "why are those renders
  so big... how do we keep them down?". Shots of a realistic set ran at 20.5-22.7 GB all morning, with no single
  regression: any small addition tipped one over the cap.

  Why: raea's brand is local work on consumer hardware, a 16 GB Mac first. A render that needs 24 GB can't run there at
  all, and on a 64 GB machine it leaves no room for a second job.

  The model this file sets:
    1. Memory is cut at the cause: a copy nobody reads after it was made is not made, or is let go once read. Nothing
       here changes what a frame looks like: every step is checked frame for frame against the binary before it.
    2. Every step is measured on the same probe, the halcyon reel's shot r109 (a walkway, a door, a bicycle; no pool
       water), as a still (frame 106) and as a sequence, with tools/memprobe (macOS `footprint` by category) and raea's
       own marks (RAEA_MEM_MARKS), on a binary built from the same tree with and without the step.
    3. The measures stay: RAEA_MEM_MARKS prints each world's meshes and images with the bytes they hold on the CPU and
       on the GPU, so a copy that comes back shows up as a number, not as a killed render.

  Background:
    Given the halcyon motel project (~/Documents/raea/raea/projects/halcyon-motel, compositions/reel.tsx, shot-r109)
    And tools/memprobe/memprobe.sh (a still) and memseq.sh (a sequence), run under antsy with --mem 20G
    And the numbers of 11-26 on the 11-25 binary: the still peaks at 14.9 GB (malloc large 6.4, malloc small 4.3,
      graphics 3.9); the sequence opens its 3D at 10.3 GB of graphics and is killed at 24-25 GB before frame 0

  Rule: the bar
    The r109 sequence peaks under 16 GB of footprint and the still under 9 GB, with the same frames as before.

  Scenario: RM0. Each world's assets after every mark
    Given the plan
      | crate       | file                              | lines | job                                                                 |
      | raea-sys-memtally | systems/memtally/src/lib.rs | 140   | after each mark (raea-render's `mem_mark`) one `mem_assets` line per App: its main world's meshes, images and storage buffers with their CPU bytes, its render world's meshes and images with their GPU bytes |
    When a render runs with RAEA_MEM_MARKS=1
    Then each mark is followed, at each App's next update, by "mem_assets app N main: meshes M (K on the CPU) X MB,
      images ... MB, buffers ... MB" and "mem_assets app N render: meshes M X MB, images M Y MB"
    And the Apps are numbered in the order they opened, so a sequence that holds two 3D worlds shows two

  @needs:RM0
  Scenario: RM1. Meshes and maps on the GPU only, once nothing on the CPU reads them
    Then a mesh raea builds (systems/mesh, its indexed buffers, meshseq) and a material's maps (systems/material maps.rs)
      keep no main-world copy after they are uploaded, where nothing in the main world reads them after: their bounds
      are taken at spawn, and picking, the end checks' clipping, raea-sys-contact, LOD and Solari's traced copy are
      each checked to read what they need first
    And Solari's traced copy of a mesh is made from the CPU copy before that copy is let go, or the mesh is built in
      Solari's layout from the start so one mesh serves both (engine/render/raytrace/src/solari.rs traceable)
    And the mem_assets lines show the main world's mesh and image bytes near zero once the scene has settled

  @needs:RM0
  Scenario: RM2. One 3D world at a time in a sequence
    Then a render never holds two 3D engines at once: where a camera in a page element makes the 3D's rows be stepped
      again (runtime/export render.rs, fed.rs), the first engine is let go before the second opens
    And the mem_assets lines of a sequence show one 3D App's render world at a time

  @needs:RM0
  Scenario: RM3. The growth while a frame settles
    Then the CPU heap's growth while a held frame settles (about 350 MB/s, still and sequence alike) is found and cut
    And the still's footprint after its frame is written is within 10% of its footprint after warm-up

  @needs:RM0
  Scenario: RM4. A texture whose path changes each frame is let go
    Then a texture a frame names (halcyon's pool: water/n-NN.png, g-NN.jpg, 96 of each) is let go, CPU and GPU, once
      no part shows it, so a sequence holds the frames in view and not every frame it passed
    And a pool shot's sequence (its caustics) holds as many textures at its last frame as at its first
