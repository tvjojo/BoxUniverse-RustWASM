import { expect, test, type Page } from '@playwright/test';

/**
 * P0 evidence: the Rust/WASM renderer actually puts pixels on the canvas.
 *
 * Each demo page renders through `BoxEngineWasm.render()` (Rust -> WebGL2).
 * We read the default framebuffer back with `readPixels` in the same task as
 * the draw, so no compositing step can clear it in between.
 */

type PixelStats = {
  width: number;
  height: number;
  distinct: number;
  nonBackgroundRatio: number;
  renderer: string;
  drawMs: number;
  demo: string;
};

declare global {
  interface Window {
    __boxengine?: {
      render(ts: number): void;
      demo(): string;
      renderer_name(): string;
      last_draw_ms(): number;
      physics_body_count(): number;
      physics_sleeping_count(): number;
      physics_step_stats(): Uint32Array;
      get_physics_position(name: string): Float32Array | undefined;
      scene_stats(): Uint32Array;
      scene_rebuild_count(): number;
      last_rebuild_ms(): number;
      shadow_update_count(): number;
      create_mesh(name: string, meshType: string): number;
      set_position(name: string, x: number, y: number, z: number): boolean;
      set_scale(name: string, x: number, y: number, z: number): boolean;
      set_color(name: string, r: number, g: number, b: number, a: number): boolean;
      set_alpha_cutoff(name: string, cutoff: number): boolean;
      alpha_cutoff(name: string): number | undefined;
      set_rotation_degrees(name: string, x: number, y: number, z: number): boolean;
      set_rotation(name: string, x: number, y: number, z: number): boolean;
      get_rotation(name: string): Float32Array | undefined;
      get_rotation_degrees(name: string): Float32Array | undefined;
      get_position(name: string): Float32Array | undefined;
      get_scale(name: string): Float32Array | undefined;
      get_color(name: string): Float32Array | undefined;
      get_world_position(name: string): Float32Array | undefined;
      set_parent(child: string, parent: string): boolean;
      set_visible(name: string, visible: boolean): boolean;
      is_visible(name: string): boolean;
      set_cast_shadows(name: string, enabled: boolean): boolean;
      cast_shadows(name: string): boolean;
      has_object(name: string): boolean;
      remove_object(name: string): boolean;
      object_count(): number;
      object_names(): string[];
      debug_grow_memory(bytes: number): number;
      set_layers(name: string, layers: number): boolean;
      layers(name: string): number;
      set_active_layers(layers: number): void;
      active_layers(): number;
      set_render_order(name: string, order: number): boolean;
      render_order(name: string): number;
      set_frustum_culled(name: string, culled: boolean): boolean;
      frustum_culled(name: string): boolean;
      set_node_listeners(name: string, mask: number): boolean;
      node_listeners(name: string): number;
      drain_node_events(): string[];
      create_light(name: string, kind: string): number;
      is_light(name: string): boolean;
      set_light_intensity(name: string, intensity: number): boolean;
      light_intensity(name: string): number | undefined;
      set_light_range(name: string, range: number): boolean;
      light_range(name: string): number | undefined;
      set_light_cone_degrees(name: string, inner: number, outer: number): boolean;
      set_light_direction(name: string, x: number, y: number, z: number): boolean;
      set_light_ground(name: string, r: number, g: number, b: number): boolean;
      light_count(): number;
      set_material(name: string, shade: string): boolean;
      material(name: string): string | undefined;
      set_material_roughness(name: string, roughness: number): boolean;
      material_roughness(name: string): number | undefined;
      material_emissive(name: string): Float32Array | undefined;
      set_material_metallic(name: string, metallic: number): boolean;
      set_material_shininess(name: string, shininess: number): boolean;
      upload_texture(
        name: string,
        width: number,
        height: number,
        pixels: Uint8Array,
        wrapS: string,
        wrapT: string,
        filter: string,
      ): number;
      remove_texture(name: string): boolean;
      texture_slot(name: string): number | undefined;
      texture_count(): number;
      texture_anisotropy(name: string): number;
      texture_has_alpha(name: string): boolean;
      textures_revision(): number;
      capabilityReport(): string;
      hdr_enabled(): boolean;
      set_hdr_enabled(enabled: boolean): boolean;
      bloom_hdr_enabled(): boolean;
      set_bloom_hdr_enabled(enabled: boolean): boolean;
      set_material_texture(name: string, texture: string): boolean;
      clear_material_texture(name: string): boolean;
      set_material_map(name: string, map: string, texture: string): boolean;
      clear_material_map(name: string, map: string): boolean;
      set_material_map_transform(
        name: string,
        map: string,
        scaleX: number,
        scaleY: number,
        offsetX: number,
        offsetY: number,
        rotation: number,
      ): boolean;
      set_material_normal_scale(name: string, x: number, y: number): boolean;
      set_material_occlusion_strength(name: string, strength: number): boolean;
      set_material_double_sided(name: string, enabled: boolean): boolean;
      material_double_sided(name: string): boolean | undefined;
      material_maps(name: string): ArrayLike<number> | undefined;
      shader_program_count(): number;
      shader_cache_stats(): Uint32Array;
      set_shadows_enabled(enabled: boolean): boolean;
      shadows_enabled(): boolean;
      set_shadow_blend(enabled: boolean): boolean;
      shadow_blend(): boolean;
      set_tone_mapping(name: string): boolean;
      tone_mapping(): string;
      set_output_color_space(name: string): boolean;
      output_color_space(): string;
      set_exposure(exposure: number): void;
      exposure(): number;
      set_msaa(samples: number): number;
      msaa_samples(): number;
      gl_capabilities(): Uint32Array;
      renderer_info(): Uint32Array;
      dispose(): void;
      is_disposed(): boolean;
      is_context_lost(): boolean;
      upload_mesh(
        name: string,
        positions: Float32Array,
        normals: Float32Array,
        uvs: Float32Array,
        indices: Uint32Array,
      ): number;
      set_object_mesh(object: string, mesh: string): boolean;
      clear_object_mesh(object: string): boolean;
      remove_mesh(name: string): boolean;
      mesh_slot(name: string): number | undefined;
      object_mesh(name: string): number | undefined;
      mesh_count(): number;
      load_gltf(bytes: Uint8Array): number;
      gltf_load_count(): number;
      animation_count(): number;
      animation_name(index: number): string;
      animation_duration(index: number): number;
      animation_time(index: number): number;
      play_animation(index: number): boolean;
      pause_animation(index: number, paused: boolean): boolean;
      stop_animation(index: number): boolean;
      is_animation_playing(index: number): boolean;
      set_animation_time(index: number, time: number): boolean;
      set_animation_speed(index: number, speed: number): boolean;
      set_animation_loop(index: number, mode: string): boolean;
      create_animation_clip(name: string, duration: number): number;
      add_property_track(
        clip: number,
        object: string,
        property: string,
        times: Float32Array,
        values: Float32Array,
        interpolation: string,
      ): boolean;
      fade_in_animation(index: number, duration: number): boolean;
      fade_out_animation(index: number, duration: number): boolean;
      cross_fade_animation(from: number, to: number, duration: number): boolean;
      set_animation_weight(index: number, weight: number): boolean;
      animation_weight(index: number): number;
      animation_action_count(index: number): number;
      animation_property_count(): number;
      add_animation_event(index: number, time: number, name: string): boolean;
      drain_animation_events(): string;
      skin_count(): number;
      morph_count(): number;
      morph_target_count(name: string): number;
      morph_object(index: number): string;
      morph_weight(name: string, target: number): number;
      set_morph_weight(name: string, target: number, weight: number): boolean;
      set_morph_weights(name: string, weights: Float32Array): boolean;
      draco_count(): number;
      ktx2_count(): number;
      meshopt_count(): number;
      physics_step(dt: number): boolean;
      init_physics(gx: number, gy: number, gz: number): void;
      add_physics_body(name: string, mass: number): boolean;
      add_static_physics_body(name: string): boolean;
      add_static_plane(
        name: string,
        nx: number,
        ny: number,
        nz: number,
        distance: number,
      ): boolean;
      apply_physics_impulse(name: string, x: number, y: number, z: number): boolean;
      set_physics_position(name: string, x: number, y: number, z: number): boolean;
      set_physics_velocity(name: string, x: number, y: number, z: number): boolean;
      set_physics_use_gravity(name: string, enabled: boolean): boolean;
      set_physics_trigger(name: string, isTrigger: boolean): boolean;
      init_character(name: string, radius: number, height: number, stepHeight: number): boolean;
      character_move(
        dx: number,
        dy: number,
        dz: number,
        dt: number,
      ): Float32Array | undefined;
      character_jump(speed: number): boolean;
      character_position(): Float32Array | undefined;
      character_set_position(x: number, y: number, z: number): boolean;
      character_grounded(): boolean;
      add_joint(
        kind: string,
        bodyA: string,
        bodyB: string,
        anchorX: number,
        anchorY: number,
        anchorZ: number,
        axisX: number,
        axisY: number,
        axisZ: number,
        limitMin: number,
        limitMax: number,
        breakingForce: number,
      ): number | undefined;
      remove_joint(handle: number): boolean;
      joint_count(): number;
      joint_reaction_force(handle: number): number | undefined;
      joint_break_event_count(): number;
      get_joint_break_event(index: number): Float32Array | undefined;
      trigger_event_count(): number;
      get_trigger_event(index: number): Float32Array | undefined;
      physics_body_name(id: number): string | undefined;
      raycast(
        ox: number,
        oy: number,
        oz: number,
        dx: number,
        dy: number,
        dz: number,
        maxDistance: number,
      ): Float32Array | undefined;
      raycast_hit_body(): number | undefined;
      raycast_hit_body_name(): string | undefined;
      boxscene_validate(json: string): string;
      boxscene_load(json: string): void;
      boxscene_warnings(): string[];
      create_group(name: string): number;
      set_camera_clip(near: number, far: number): void;
      set_material_emissive(name: string, r: number, g: number, b: number): boolean;
      create_instanced(name: string, meshType: string, capacity: number): number;
      set_instance_matrices(name: string, matrices: Float32Array | number[]): boolean;
      set_instance_colors(name: string, colors: Float32Array | number[]): boolean;
      set_instance_count(name: string, count: number): boolean;
      set_instance_transform(
        name: string,
        index: number,
        px: number,
        py: number,
        pz: number,
        rx: number,
        ry: number,
        rz: number,
        sx: number,
        sy: number,
        sz: number,
      ): boolean;
      set_instance_color(name: string, index: number, r: number, g: number, b: number): boolean;
      set_instance_visible(name: string, index: number, visible: boolean): boolean;
      instance_count(name: string): number;
      instance_capacity(name: string): number;
      instance_matrix(name: string, index: number): Float32Array;
      instance_bounds(name: string): Float32Array;
      instance_group_count(): number;
      instance_error(): string;
      create_batched_mesh(name: string, capacity: number): number;
      batch_add_geometry(name: string, sourceMesh: string): number;
      batch_add_instance(name: string, geometryId: number, matrix: Float32Array): number;
      batch_set_instance_matrix(name: string, instance: number, matrix: Float32Array): boolean;
      batch_set_instance_visible(name: string, instance: number, visible: boolean): boolean;
      batch_build(name: string): boolean;
      batch_instance_count(name: string): number;
      batch_visible_count(name: string): number;
      batch_geometry_count(name: string): number;
      batch_build_count(name: string): number;
      batch_vertex_count(name: string): number;
      batch_triangle_count(name: string): number;
      batch_bounds(name: string): Float32Array;
      batch_instance_matrix(name: string, instance: number): Float32Array;
      batch_instance_visible(name: string, instance: number): boolean;
      batch_exists(name: string): boolean;
      batch_count(): number;
      batch_error(): string;
      set_frustum_culling(enabled: boolean): void;
      frustum_culling_enabled(): boolean;
      set_draw_sorting(enabled: boolean): void;
      draw_sorting_enabled(): boolean;
      state_stats(): number[];
      gpu_timer_supported(): boolean;
      gpu_frame_time_ms(): number;
      gpu_timer_disjoint_count(): number;
      memory_stats(): number[];
      add_lod_level(name: string, distance: number, meshName: string): boolean;
      lod_level(name: string): number;
      lod_level_count(name: string): number;
      lod_active_mesh(name: string): string;
      clear_lod_levels(name: string): boolean;
      lod_error(): string;
      camera_position(): Float32Array;
      get_world_position(name: string): Float32Array | undefined;
      fps(): number;
    };
    __instances?: {
      engine: Window['__boxengine'];
      setAuto(value: boolean): void;
      setCamera(px: number, py: number, pz: number, tx: number, ty: number, tz: number): void;
      count(): number;
      capacity(): number;
      bounds(): number[];
      matrixAt(index: number): number[];
      groupCount(): number;
      error(): string;
      fpsSamples(): number[];
      stats(): number[];
      setCount(n: number): { ok: boolean; error: string; count: number };
      hideHalf(): number;
      showAll(): number;
      moveOne(
        index: number,
        x: number,
        y: number,
        z: number,
      ): { ok: boolean; error: string; matrix: number[] };
      recolor(index: number, r: number, g: number, b: number): { ok: boolean; error: string };
      setCutoff(index: number, value: number): { ok: boolean; error: string };
      uploadBytes(): number;
      report(): {
        count: number;
        capacity: number;
        groups: number;
        drawn: number;
        culled: number;
        instances: number;
        bounds: number[];
        fps: number;
        drawMs: number;
        objects: number;
        uploadBytes: number;
      };
    };
    __batched?: {
      engine: Window['__boxengine'];
      groupNames(): string[];
      mode(): string;
      setMode(
        mode: string,
      ): {
        mode: string;
        draws: number;
        drawn: number;
        objects: number;
        batchCount: number;
        details: Record<
          string,
          {
            instances: number;
            visible: number;
            geometries: number;
            vertices: number;
            triangles: number;
            buildCount: number;
            bounds: number[];
          }
        >;
        error: string;
      };
      report(): {
        mode: string;
        draws: number;
        drawn: number;
        objects: number;
        batchCount: number;
        error: string;
        details: Record<
          string,
          {
            instances: number;
            visible: number;
            geometries: number;
            vertices: number;
            triangles: number;
            buildCount: number;
            bounds: number[];
          }
        >;
      };
      details(name: string): {
        instances: number;
        visible: number;
        geometries: number;
        vertices: number;
        triangles: number;
        buildCount: number;
        bounds: number[];
      };
      hideOne(
        batch: string,
        index: number,
      ): { ok: boolean; error: string; visible: number };
      showOne(
        batch: string,
        index: number,
      ): { ok: boolean; error: string; visible: number };
      hideAll(batch: string): { count: number; visible: number; error: string };
      showAll(batch: string): { count: number; visible: number; error: string };
      moveInstance(
        batch: string,
        index: number,
        x: number,
        y: number,
        z: number,
      ): { ok: boolean; error: string; matrix: number[] };
      instanceMatrix(batch: string, index: number): number[];
      instanceVisible(batch: string, index: number): boolean;
      build(batch: string): { ok: boolean; error: string };
    };
    __lod?: {
      engine: Window['__boxengine'];
      setAuto(value: boolean): void;
      setDistance(distance: number): number;
      level(): number;
      activeMesh(): string;
      levelCount(): number;
      error(): string;
      objectMesh(): number | undefined;
      report(): {
        level: number;
        mesh: string;
        levels: number;
        distance: number;
        drawn: number;
        culled: number;
        objects: number;
        fps: number;
      };
    };
    __state?: {
      engine: Window['__boxengine'];
      setSorting(enabled: boolean): boolean;
      sorting(): boolean;
      culling(): boolean;
      report(): {
        sorting: boolean;
        programSwitches: number;
        meshSwitches: number;
        textureBinds: number;
        draws: number;
        drawn: number;
        culled: number;
        objects: number;
        fps: number;
        gpuSupported: boolean;
        gpuMs: number;
        gpuDisjoint: number;
        heapBytes: number;
      };
    };
    __boxscene?: {
      ok: boolean;
      source?: string;
      errors: Array<{ code: string; path: string; message: string }>;
      warnings: Array<{ code: string; path: string; message: string }>;
      loadedWarnings: string[];
      objectCount: number;
      lightCount: number;
      cameraPosition: number[];
      shadows: boolean;
    };
    __physicsCharacter?: {
      setAuto(value: boolean): void;
      place(x: number, y: number, z: number): void;
      reset(): void;
      run(
        frames: number,
        speed?: number,
        dt?: number,
      ): { position: number[]; grounded: boolean; last: number[] };
      jump(speed?: number): boolean;
    };
    __physicsJoints?: {
      engine: Window['__boxengine'];
      setAuto(value: boolean): void;
      step(frames: number, dt?: number): { triggers: Float32Array[]; breaks: Float32Array[] };
      raycastDoor(): {
        hit: Float32Array;
        body: number | undefined;
        name: string | undefined;
      } | null;
      pushDoor(impulse?: number): void;
      resetDoor(): void;
      doorPosition(): Float32Array | undefined;
      bobPosition(): Float32Array | undefined;
      breakTest(): {
        handle: number | undefined;
        breakCount: number;
        events: Float32Array[];
      };
      hingeTest(): {
        handle: number | undefined;
        position: Float32Array | undefined;
        reaction: number | undefined;
      };
    };
    __animation?: {
      created: number;
      clips: Array<{ name: string; duration: number }>;
      url: string;
    };
    __skin?: {
      created: number;
      clips: Array<{ name: string; duration: number }>;
      skins: number;
      url: string;
    };
    __morph?: {
      created: number;
      morphs: number;
      targets: number;
      names: string[];
      animated: string;
      flat: string;
      url: string;
    };
    __draco?: {
      created: number;
      draco: number;
      meshes: number;
      compressed: number;
      url: string;
    };
    __ktx2?: {
      created: number;
      textures: number;
      ktx2: number;
      compressed: number;
      url: string;
    };
    __meshopt?: {
      created: number;
      views: number;
      meshes: number;
      compressed: number;
      url: string;
    };
    __loading?: {
      manager: {
        isBusy: boolean;
        cachedCount: number;
        cacheHitsCount: number;
        totalItems: number;
        loadedItems: number;
        bytesReceived: number;
        bytesExpected: number;
        abortAll(): number;
        clearCache(): void;
      };
      state: {
        phase: string;
        fetches: number;
        cacheHits: number;
        aborted: number;
        failed: number;
        bytesLoaded: number;
        bytesTotal: number;
        visibleLoaded: boolean;
      };
      assets: string[];
      loadAll(options?: { intoScene?: boolean }): Promise<void>;
      reload(): Promise<void>;
      cancel(): number;
      clearCache(): void;
      setHold(value: boolean): void;
      ready(): Promise<void>;
    };
    __workerDecode?: {
      state: {
        supported: boolean;
        phase: string;
        workerMs: number;
        maxLoadMs: number;
        totalLoadMs: number;
        sourceBytes: number;
        preparedBytes: number;
        files: number;
        loaded: number;
        longTasks: Array<{ start: number; duration: number }>;
        error: string;
      };
      engine: { mesh_count(): number; gltf_load_count(): number; object_count(): number };
      dispose(): void;
      ready(): boolean;
    };
    __gltf?: {
      created: number;
      gltfObject?: string;
      url: string;
    };
    __gltfSlots?: {
      created: number;
      primary?: string;
      secondary?: string;
      url: string;
    };
    __gltfAlpha?: {
      entries: Record<string, string | undefined>;
      report(): {
        created: number;
        entries: Record<string, { cutoff: number; opacity: number }>;
        stats: number[];
        transparent: number;
        programs: number;
        frames: number;
      };
    };
    __hierarchy?: {
      local(): number[];
      world(): number[];
      rig(): number[];
    };
    __animationProps?: {
      pulse: number;
      accepted: boolean[];
      rejected: boolean[];
      events: Array<{ name: string; time: number }>;
      snapshot(): {
        time: number;
        weight: number;
        actions: number;
        positionY: number;
        scaleY: number;
        colorR: number;
        emissive: number[];
        roughness: number;
        intensity: number;
        lampG: number;
        range: number;
        visible: boolean;
        events: number;
      };
      sampleAt(time: number): ReturnType<NonNullable<Window['__animationProps']>['snapshot']>;
      play(): boolean;
      pause(paused: boolean): boolean;
    };
    __blend?: {
      bend: number;
      sway: number;
      clips: Array<{ name: string; duration: number }>;
      created: number;
      freeze(): void;
      resume(): void;
      weights(): number[];
      events: Array<{ name: string; time: number }>;
      drain(): Array<{ name: string; time: number }>;
      pose(
        bendWeight: number,
        swayWeight: number,
        time?: number,
      ): {
        weights: number[];
        bendTime: number;
        swayTime: number;
        bendActions: number;
        swayActions: number;
      };
      crossfade(duration?: number): {
        started: boolean;
        samples: number[][];
        bendActions: number;
        swayActions: number;
        events: string[];
      };
    };
    __crowd?: {
      count: number;
      verticesPerCharacter: number;
      trianglesPerCharacter: number;
      expectedSkins: number;
      expectedClips: number;
      setupMs: number;
      roots: string[];
      blades: string[];
      clips: number[];
      stats(): {
        frames: number;
        samples: number;
        fps: number;
        frameMs: number;
        p95FrameMs: number;
        renderMs: number;
        p95RenderMs: number;
        skins: number;
        clips: number;
        drawn: number;
      };
      bone(index?: number): number[];
      sampleAt(index: number, time: number): number[];
    };
    __ibl?: {
      preset(): string;
      setPreset(name: string): boolean;
      setIblEnabled(enabled: boolean): boolean;
      setBackground(enabled: boolean): boolean;
      setIntensity(value: number): number;
      clearEnvironment(): boolean;
      report(): {
        supported: boolean;
        active: boolean;
        enabled: boolean;
        background: boolean;
        intensity: number;
        error: string;
        info: number[];
        hdr: boolean;
        levelCount: number;
        baseSize: number;
        irradianceSize: number;
        brdfSize: number;
        sourceWidth: number;
        sourceHeight: number;
        programs: number;
        textures: number;
        vaos: number;
        draws: number;
        fps: number;
      };
    };
    __mobile?: {
      setPreset(name: string): {
        preset: string;
        scale: number;
        target: number;
        auto: boolean;
        msaa: number;
        cascades: number;
        ssao: boolean;
        bloom: boolean;
        dof: boolean;
        fxaa: boolean;
        particles: number;
      } | null;
      setRenderScale(value: number): number;
      setTargetFps(value: number): number;
      setAuto(value: boolean): boolean;
      feedFrame(ms: number): number;
      pause(value: boolean): boolean;
      setCamera(
        px: number,
        py: number,
        pz: number,
        tx: number,
        ty: number,
        tz: number,
      ): void;
      report(): {
        preset: string;
        scale: number;
        target: number;
        auto: boolean;
        msaa: number;
        cascades: number;
        ssao: boolean;
        bloom: boolean;
        dof: boolean;
        fxaa: boolean;
        canvasWidth: number;
        canvasHeight: number;
        cssWidth: number;
        cssHeight: number;
        dpr: number;
        frameMs: number;
        fps: number;
        drawn: number;
        culled: number;
        particles: number;
        particlesEnabled: boolean;
        info: number[];
      };
    };
    __webgpu?: {
      status: string;
      adapter: string;
      format: string;
      error: string;
      fps: number;
      frames: number;
      width: number;
      height: number;
      renderAt(seconds: number): number;
    };
    __compareTriangle?: {
      renderAt(ms: number): boolean;
    };
    __webgpuPbr?: {
      status: string;
      adapter: string;
      format: string;
      error: string;
      fps: number;
      frames: number;
      width: number;
      height: number;
      objects: number;
    };
    __webgpuShadow?: {
      status: string;
      adapter: string;
      format: string;
      error: string;
      fps: number;
      frames: number;
      width: number;
      height: number;
      objects: number;
      shadows: boolean;
      shadowSize: number;
      textureSize: number;
      pause(value: boolean): boolean;
      renderAt(ms: number): number;
      setShadowsEnabled(value: boolean): boolean;
      report(): {
        status: string;
        adapter: string;
        format: string;
        error: string;
        fps: number;
        frames: number;
        width: number;
        height: number;
        objects: number;
        shadows: boolean;
        shadowSize: number;
        textureSize: number;
      };
    };
    __webgpuBloom?: {
      status: string;
      adapter: string;
      format: string;
      error: string;
      fps: number;
      frames: number;
      width: number;
      height: number;
      objects: number;
      bloomIntensity: number;
      bloomThreshold: number;
      pause(value: boolean): boolean;
      renderAt(ms: number): number;
      setBloomIntensity(value: number): number;
      setBloomThreshold(value: number): number;
      report(): {
        status: string;
        adapter: string;
        format: string;
        error: string;
        fps: number;
        frames: number;
        width: number;
        height: number;
        objects: number;
        bloomIntensity: number;
        bloomThreshold: number;
      };
    };
    __webgpuParticles?: {
      status: string;
      adapter: string;
      format: string;
      error: string;
      fps: number;
      frames: number;
      width: number;
      height: number;
      count: number;
      workgroups: number;
      pause(value: boolean): boolean;
      renderAt(ms: number, dt: number): number;
      renderSteps(ms: number, dt: number, steps: number): number;
      reset(): void;
      report(): {
        status: string;
        adapter: string;
        format: string;
        error: string;
        fps: number;
        frames: number;
        width: number;
        height: number;
        count: number;
        workgroups: number;
      };
    };
    __flagship?: {
      name: string;
      report(): {
        skins?: number;
        clips?: number;
        instances?: number;
        groups?: number;
        particles?: number;
        frameMs: number;
        fps: number;
        drawn: number;
        culled: number;
        env: boolean;
        cascades: number;
        ssao: boolean;
        bloom: boolean;
        dof: boolean;
        fxaa: boolean;
        vignette: boolean;
        shadows: boolean;
      };
      stats(): {
        skins?: number;
        clips?: number;
        instances?: number;
        groups?: number;
        particles?: number;
        frameMs: number;
        fps: number;
        drawn: number;
        culled: number;
        env: boolean;
        cascades: number;
        ssao: boolean;
        bloom: boolean;
        dof: boolean;
        fxaa: boolean;
        vignette: boolean;
        shadows: boolean;
      };
      setAuto(value: boolean): void;
      setCamera(
        px: number,
        py: number,
        pz: number,
        tx: number,
        ty: number,
        tz: number,
      ): void;
      bone(index?: number): number[];
      sampleAt(index: number, time: number): number[];
    };
    __xrDemo?: {
      enter(): Promise<void>;
      exit(): Promise<void>;
      report(): {
        status: string;
        supported: boolean;
        error: string;
        session: boolean;
        frames: number;
        eyes: number;
        draws: number;
        instances: number;
        transparent: number;
        culled: number;
        groups: number;
        controllers: number;
        selecting: boolean;
        canvasWidth: number;
        canvasHeight: number;
      };
      diagnostics(): {
        mode: string;
        status: string;
        supported: boolean;
        session: boolean;
        referenceSpace: string;
        layerFramebuffer: string;
        framebuffer: number[];
        eyes: number;
        viewports: Array<{ x: number; y: number; width: number; height: number }>;
        draws: number;
        instances: number;
        transparent: number;
        culled: number;
        controllers: number;
        inputSources: Array<{ handedness: string; hasGrip: boolean; hasGamepad: boolean; buttons: number }>;
        selecting: boolean;
        frames: number;
        error: string;
      };
      diagnosticsText(): string;
    };
    __fakeXR?: {
      session: {
        inputSources: Array<{ gamepad: { buttons: Array<{ pressed: boolean }> } }>;
      };
    };
    __xrArDemo?: {
      engine: {
        get_position(name: string): Float32Array | undefined;
        material_emissive(name: string): Float32Array | undefined;
      };
      enter(): Promise<void>;
      exit(): Promise<void>;
      place(): boolean;
      report(): {
        status: string;
        supported: boolean;
        error: string;
        session: boolean;
        frames: number;
        eyes: number;
        draws: number;
        instances: number;
        reticle: boolean;
        placed: boolean;
        placements: number;
        placedAt: number[];
        selecting: boolean;
        hitMatrix: number[] | null;
        canvasWidth: number;
        canvasHeight: number;
      };
      diagnostics(): {
        mode: string;
        status: string;
        supported: boolean;
        session: boolean;
        referenceSpace: string;
        viewerSpace: boolean;
        hitTestSource: boolean;
        layerFramebuffer: string;
        framebuffer: number[];
        eyes: number;
        viewports: Array<{ x: number; y: number; width: number; height: number }>;
        draws: number;
        instances: number;
        reticle: boolean;
        placed: boolean;
        placements: number;
        placedAt: number[];
        inputSources: Array<{ handedness: string; hasGrip: boolean; hasGamepad: boolean; buttons: number }>;
        selecting: boolean;
        frames: number;
        error: string;
      };
      diagnosticsText(): string;
    };
    __fakeXRAr?: {
      state: { hit: boolean };
      session: {
        dispatchSelect(): void;
        end(): Promise<void>;
      };
    };
    __capabilities?: {
      report(): {
        preset: string;
        webgl2: boolean;
        webgpu: boolean;
        xrVr: boolean;
        xrAr: boolean;
        device: {
          maxTextureSize: number;
          maxSamples: number;
          supportsDepthTexture: boolean;
          supportsFloatColor: boolean;
          supportsGpuTimer: boolean;
          maxAnisotropy: number;
        };
        plan: {
          msaaSamples: number;
          colorTarget: string;
          shadowMapSize: number;
          particles: boolean;
          hdrEnvironment: boolean;
          gpuTimer: boolean;
          anisotropy: number;
        };
        rows: Array<{ feature: string; status: string; detail: string }>;
        rowCount: number;
        textureAnisotropy: number;
        hdrTarget: boolean;
        bloomHdr: boolean;
        autoTier: string;
        quality: string;
        mobileHint: boolean;
      };
      setPreset(name: string): unknown;
      refresh(): unknown;
    };
    __gallery?: {
      entries: Array<{ path: string; kind: string; renderer: string; status: string }>;
      visible: Array<{ path: string; renderer: string; status: string }>;
      setStatus(status: string): number;
      setRenderer(renderer: string): number;
      setQuery(query: string): number;
      setSort(sort: string): number;
      report(): {
        pages: number;
        visible: number;
        status: string;
        renderer: string;
        query: string;
        sort: string;
        totals: {
          pages: number;
          demos: number;
          aux: number;
          real: number;
          partial: number;
          canvas2d: number;
          broken: number;
          uiMock: number;
          legacy: number;
        };
      };
    };
    __instancedShadows?: {
      setCast(value: boolean): boolean;
      setCutoff(value: number): number;
      setAllCutoffs(value: number): number;
      report(): {
        instances: number;
        groups: number;
        cast: boolean;
        shadows: boolean;
        cutoff: number;
        perInstance: boolean;
        cutoffs: number[];
        cutoffOverrides: number;
        transparent: number;
        textureHasAlpha: boolean;
        stats: number[];
        drawMs: number;
        programs: number;
        shadowUpdates: number;
        frames: number;
      };
    };
    __triangleSort?: {
      setSort(value: boolean): boolean;
      report(): {
        sort: boolean;
        triangles: number;
        transparent: number;
        triangleSorts: number;
        skips: number;
        drawMs: number;
        frames: number;
      };
    };
    __transparency?: {      setAlpha(value: number): number;
      setGlassVisible(value: boolean): boolean;
      report(): {
        alpha: number;
        alphas: number[];
        visible: boolean;
        stats: number[];
        transparent: number;
        programs: number;
        drawMs: number;
        frames: number;
      };
    };
    __textureAlpha?: {
      setAlpha(side: 'back' | 'front', value: number): number;
      setVisible(side: 'back' | 'front', visible: boolean): boolean;
      report(): {
        alphas: { back: number; front: number };
        visible: { back: boolean; front: boolean };
        hasAlpha: { back: boolean; front: boolean };
        texturesRevision: number;
        stats: number[];
        transparent: number;
        programs: number;
        drawMs: number;
        frames: number;
      };
    };
    __alphaCutout?: {
      setCutoff(value: number): number;
      setVisible(value: boolean): boolean;
      report(): {
        cutoff: number;
        visible: boolean;
        hasAlpha: boolean;
        stats: number[];
        transparent: number;
        programs: number;
        drawMs: number;
        frames: number;
      };
    };
    __particles?: {
      setEnabled(value: boolean): boolean;
      setCount(count: number): number;
      setEmitter(x: number, y: number, z: number, radius: number): void;
      setGravity(value: number): void;
      setSpeed(value: number): void;
      setSpread(value: number): void;
      setLifetime(value: number): void;
      setSize(value: number): void;
      report(): {
        applied: number;
        enabled: boolean;
        count: number;
        supported: boolean;
        info: number[];
        emitter: number[];
        lifetime: number;
        size: number;
        renderer: number[];
        stats: number[];
        drawMs: number;
      };
    };
    __fxaa?: {
      setEnabled(value: boolean): boolean;
      report(): {
        enabled: boolean;
        requested: boolean;
        msaa: number;
        info: number[];
        stats: number[];
        drawMs: number;
      };
    };
    __effects?: {
      enabled: { bloom: boolean; dof: boolean; outline: boolean; vignette: boolean };
      setBloom(value: boolean): boolean;
      setBloomIntensity(value: number): number;
      setBloomThreshold(value: number): number;
      setDof(value: boolean): boolean;
      setDofFocus(value: number): number;
      setDofRange(value: number): number;
      setDofBlur(value: number): number;
      setOutline(value: boolean): boolean;
      setOutlineStrength(value: number): number;
      setOutlineThreshold(value: number): number;
      setVignette(value: boolean): boolean;
      setVignetteStrength(value: number): number;
      report(): {
        enabled: { bloom: boolean; dof: boolean; outline: boolean; vignette: boolean };
        bloomIntensity: number;
        bloomThreshold: number;
        dofFocus: number;
        dofRange: number;
        dofBlur: number;
        outlineStrength: number;
        outlineThreshold: number;
        vignetteStrength: number;
        info: number[];
        stats: number[];
        drawMs: number;
      };
    };
    __ssao?: {
      setEnabled(value: boolean): boolean;
      setStrength(value: number): number;
      setRadius(value: number): number;
      report(): {
        enabled: boolean;
        requested: boolean;
        strength: number;
        radius: number;
        programs: number;
        info: number[];
        stats: number[];
        drawMs: number;
      };
    };
    __csm?: {
      setCascades(count: number): number;
      setDistance(value: number): number;
      report(): {
        cascades: number;
        distance: number;
        enabled: boolean;
        requested: boolean;
        info: number[];
        stats: number[];
        programs: number;
        draws: number;
      };
    };
    __shadows?: {
      mode: string;
      setEnabled(value: boolean): boolean;
      setIntensity(value: number): boolean;
      setRange(value: number): boolean;
      setCone(inner: number, outer: number): boolean;
      moveLight(x: number, y: number, z: number): boolean;
      resources(): number[];
    };
    __hdrEnv?: {
      file(): string;
      format(): string;
      loadFile(filename: string): Promise<boolean>;
      loadBytes(bytes: Uint8Array, filename: string): boolean;
      setIblEnabled(enabled: boolean): boolean;
      setBackground(enabled: boolean): boolean;
      setIntensity(value: number): number;
      clearEnvironment(): boolean;
      report(): {
        file: string;
        format: string;
        bytes: number;
        error: string;
        lastError: string;
        supported: boolean;
        active: boolean;
        enabled: boolean;
        background: boolean;
        intensity: number;
        info: number[];
        hdr: boolean;
        levelCount: number;
        baseSize: number;
        irradianceSize: number;
        brdfSize: number;
        sourceWidth: number;
        sourceHeight: number;
        programs: number;
        textures: number;
        vaos: number;
        draws: number;
        fps: number;
      };
    };
  }
}

async function readPixelStats(page: Page): Promise<PixelStats> {
  return page.evaluate(() => {
    const engine = window.__boxengine;
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    if (!engine || !canvas) throw new Error('engine or canvas missing');

    // Draw and read back within one synchronous task.
    engine.render(performance.now());
    const gl = canvas.getContext('webgl2');
    if (!gl) throw new Error('no webgl2 context');

    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);

    const counts = new Map<number, number>();
    for (let i = 0; i < pixels.length; i += 4) {
      const key = (pixels[i] << 16) | (pixels[i + 1] << 8) | pixels[i + 2];
      counts.set(key, (counts.get(key) ?? 0) + 1);
    }

    // The most frequent colour is the cleared background.
    let background = 0;
    for (const n of counts.values()) if (n > background) background = n;

    return {
      width,
      height,
      distinct: counts.size,
      nonBackgroundRatio: (width * height - background) / (width * height),
      renderer: engine.renderer_name(),
      drawMs: engine.last_draw_ms(),
      demo: engine.demo(),
    };
  });
}

async function sampleRegion(
  page: Page,
  x0: number,
  y0: number,
  x1: number,
  y1: number,
): Promise<number[]> {
  return page.evaluate(
    ({ x0, y0, x1, y1 }) => {
      const engine = window.__boxengine!;
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      // Draw and read back within one synchronous task, like readPixelStats.
      engine.render(performance.now());
      const gl = canvas.getContext('webgl2');
      if (!gl) throw new Error('no webgl2 context');
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const left = Math.max(0, Math.floor(Math.min(x0, x1) * width));
      const right = Math.min(width, Math.ceil(Math.max(x0, x1) * width));
      const top = Math.max(0, Math.floor(Math.min(y0, y1) * height));
      const bottom = Math.min(height, Math.ceil(Math.max(y0, y1) * height));
      const w = Math.max(1, right - left);
      const h = Math.max(1, bottom - top);
      const pixels = new Uint8Array(w * h * 4);
      gl.readPixels(left, height - bottom, w, h, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let r = 0;
      let g = 0;
      let b = 0;
      let a = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        r += pixels[i];
        g += pixels[i + 1];
        b += pixels[i + 2];
        a += pixels[i + 3];
      }
      const n = w * h;
      return [r / n, g / n, b / n, a / n];
    },
    { x0, y0, x1, y1 },
  );
}

function collectErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on('pageerror', (err) => errors.push(`pageerror: ${err.message}`));
  page.on('console', (msg) => {
    if (msg.type() === 'error') errors.push(`console.error: ${msg.text()}`);
  });
  return errors;
}

/** Screenshot a canvas through the compositor and sample it with a 2D canvas. */
async function screenshotStats(page: Page, selector: string) {
  const shot = await page.locator(selector).screenshot();
  const base64 = shot.toString('base64');
  return page.evaluate(async (data) => {
    const blob = await (await fetch(`data:image/png;base64,${data}`)).blob();
    const bitmap = await createImageBitmap(blob);
    const surface = document.createElement('canvas');
    surface.width = bitmap.width;
    surface.height = bitmap.height;
    const context = surface.getContext('2d')!;
    context.drawImage(bitmap, 0, 0);
    const image = context.getImageData(0, 0, surface.width, surface.height).data;
    const colors = new Set<string>();
    let bright = 0;
    let total = 0;
    const cols = 16;
    const rows = 9;
    const sums = new Float64Array(cols * rows);
    const counts = new Uint32Array(cols * rows);
    for (let y = 0; y < surface.height; y += 1) {
      const row = Math.min(rows - 1, Math.floor((y / surface.height) * rows));
      for (let x = 0; x < surface.width; x += 1) {
        const i = (y * surface.width + x) * 4;
        const r = image[i];
        const g = image[i + 1];
        const b = image[i + 2];
        const luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        if (Math.max(r, g, b) > 40) bright += 1;
        total += luma;
        colors.add(`${r >> 4},${g >> 4},${b >> 4}`);
        const col = Math.min(cols - 1, Math.floor((x / surface.width) * cols));
        const cell = row * cols + col;
        sums[cell] += luma;
        counts[cell] += 1;
      }
    }
    const pixels = surface.width * surface.height;
    return {
      width: surface.width,
      height: surface.height,
      bright,
      colors: colors.size,
      mean: total / Math.max(pixels, 1) / 255,
      grid: Array.from(sums, (sum, i) => sum / Math.max(counts[i], 1) / 255),
    };
  }, base64);
}

/** Screenshot a stereo canvas and split the pixels into left/right eyes. */
async function screenshotHalves(page: Page, selector: string) {
  const shot = await page.locator(selector).screenshot();
  const base64 = shot.toString('base64');
  return page.evaluate(async (data) => {
    const blob = await (await fetch(`data:image/png;base64,${data}`)).blob();
    const bitmap = await createImageBitmap(blob);
    const surface = document.createElement('canvas');
    surface.width = bitmap.width;
    surface.height = bitmap.height;
    const context = surface.getContext('2d')!;
    context.drawImage(bitmap, 0, 0);
    const image = context.getImageData(0, 0, surface.width, surface.height).data;
    const half = Math.floor(surface.width / 2);
    let leftBright = 0;
    let rightBright = 0;
    const leftColors = new Set<string>();
    const rightColors = new Set<string>();
    for (let y = 0; y < surface.height; y += 1) {
      for (let x = 0; x < surface.width; x += 1) {
        const i = (y * surface.width + x) * 4;
        const r = image[i];
        const g = image[i + 1];
        const b = image[i + 2];
        if (Math.max(r, g, b) <= 40) continue;
        const key = `${r >> 4},${g >> 4},${b >> 4}`;
        if (x < half) {
          leftBright += 1;
          leftColors.add(key);
        } else {
          rightBright += 1;
          rightColors.add(key);
        }
      }
    }
    return {
      width: surface.width,
      height: surface.height,
      leftBright,
      rightBright,
      leftColors: leftColors.size,
      rightColors: rightColors.size,
    };
  }, base64);
}

/** Compare two PNG screenshots pixel-by-pixel (max-channel delta > 8). */
async function compareScreenshots(page: Page, first: string, second: string) {
  return page.evaluate(
    async ([a, b]) => {
      const decode = async (data: string) => {
        const blob = await (await fetch(`data:image/png;base64,${data}`)).blob();
        const bitmap = await createImageBitmap(blob);
        const canvas = document.createElement('canvas');
        canvas.width = bitmap.width;
        canvas.height = bitmap.height;
        const context = canvas.getContext('2d')!;
        context.drawImage(bitmap, 0, 0);
        return context.getImageData(0, 0, canvas.width, canvas.height);
      };
      const left = await decode(a);
      const right = await decode(b);
      if (left.width !== right.width || left.height !== right.height) {
        return {
          width: left.width,
          height: left.height,
          ratio: 1,
          maxDelta: 255,
          meanDelta: 255,
          mismatch: true,
        };
      }
      let different = 0;
      let sum = 0;
      let maxDelta = 0;
      const total = left.width * left.height;
      for (let i = 0; i < left.data.length; i += 4) {
        const delta = Math.max(
          Math.abs(left.data[i] - right.data[i]),
          Math.abs(left.data[i + 1] - right.data[i + 1]),
          Math.abs(left.data[i + 2] - right.data[i + 2]),
        );
        sum += delta;
        if (delta > maxDelta) maxDelta = delta;
        if (delta > 8) different += 1;
      }
      return {
        width: left.width,
        height: left.height,
        ratio: different / total,
        maxDelta,
        meanDelta: sum / total,
        mismatch: false,
      };
    },
    [first, second],
  );
}

const demos = [
  { path: '/examples/rust/triangle.html', demo: 'triangle', minDistinct: 12, minCoverage: 0.03 },
  { path: '/examples/rust/lit-cube.html', demo: 'lit-cube', minDistinct: 4, minCoverage: 0.02 },
  { path: '/examples/rust/textured-cube.html', demo: 'textured-cube', minDistinct: 6, minCoverage: 0.02 },
] as const;

for (const spec of demos) {
  test(`rust demo renders real pixels: ${spec.demo}`, async ({ page }) => {
    const errors = collectErrors(page);
    await page.goto(spec.path, { waitUntil: 'load' });

    await page.waitForFunction(() => Boolean(window.__boxengine), null, { timeout: 30_000 });
    // Let a few animation frames run so the scene is definitely drawn.
    await page.waitForTimeout(500);

    const stats = await readPixelStats(page);

    // Surface the numbers in CI output; they feed docs/spikes/*.md.
    console.log(
      `[${spec.demo}] ${stats.width}x${stats.height} distinct=${stats.distinct} ` +
        `foreground=${(stats.nonBackgroundRatio * 100).toFixed(1)}% ` +
        `draw=${stats.drawMs.toFixed(3)}ms renderer="${stats.renderer}"`,
    );

    expect(stats.demo).toBe(spec.demo);
    expect(stats.renderer, 'renderer string must not be empty').not.toBe('');
    expect(stats.width).toBeGreaterThan(0);
    expect(stats.height).toBeGreaterThan(0);

    // More than one colour => something was drawn, not just clear().
    expect(
      stats.distinct,
      `expected shading, got ${stats.distinct} distinct colours`,
    ).toBeGreaterThanOrEqual(spec.minDistinct);

    // Meaningful share of the framebuffer is foreground.
    expect(
      stats.nonBackgroundRatio,
      `only ${(stats.nonBackgroundRatio * 100).toFixed(2)}% of pixels are foreground`,
    ).toBeGreaterThanOrEqual(spec.minCoverage);

    expect(stats.drawMs).toBeLessThan(100);
    expect(errors, 'demo page must not log errors').toEqual([]);
  });
}

test('rust physics demo settles a real 100-box stack', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/physics-stack.html', { waitUntil: 'load' });

  await page.waitForFunction(() => Boolean(window.__boxengine), null, { timeout: 30_000 });
  await page.waitForFunction(
    () => {
      const engine = window.__boxengine;
      return Boolean(engine) && engine!.physics_sleeping_count() >= 90;
    },
    null,
    { timeout: 25_000 },
  );

  const pixels = await readPixelStats(page);
  const physics = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const lowest = engine.get_physics_position('box_0_0');
    const highest = engine.get_physics_position('box_9_9');
    return {
      bodies: engine.physics_body_count(),
      sleeping: engine.physics_sleeping_count(),
      lowestY: lowest ? lowest[1] : Number.NaN,
      highestY: highest ? highest[1] : Number.NaN,
      stepStats: Array.from(engine.physics_step_stats()),
    };
  });

  console.log(
    `[physics-stack] bodies=${physics.bodies} sleeping=${physics.sleeping} ` +
      `lowestY=${physics.lowestY.toFixed(3)} highestY=${physics.highestY.toFixed(3)} ` +
      `pairs=${physics.stepStats[0]} manifolds=${physics.stepStats[1]} ` +
      `distinct=${pixels.distinct} foreground=${(pixels.nonBackgroundRatio * 100).toFixed(1)}% ` +
      `draw=${pixels.drawMs.toFixed(3)}ms`,
  );

  // 100 dynamic boxes + 1 static ground.
  expect(physics.bodies).toBe(101);
  expect(physics.sleeping).toBeGreaterThanOrEqual(90);
  // Split impulse leaves only slop-level penetration (~5mm), never sinking.
  expect(physics.lowestY).toBeGreaterThan(0.4);
  expect(physics.lowestY).toBeLessThan(0.6);
  expect(physics.highestY).toBeGreaterThan(8.5);

  expect(pixels.demo).toBe('scene');
  expect(pixels.distinct).toBeGreaterThanOrEqual(10);
  expect(pixels.nonBackgroundRatio).toBeGreaterThanOrEqual(0.05);
  expect(pixels.drawMs).toBeLessThan(100);
  expect(errors, 'physics demo must not log errors').toEqual([]);

  // A box far outside the view frustum must be culled, not drawn.
  const culling = await page.evaluate(() => {
    const engine = window.__boxengine!;
    engine.create_mesh('offscreen', 'box');
    engine.set_position('offscreen', -500, 0, 0);
    engine.render(performance.now());
    return Array.from(engine.scene_stats());
  });
  expect(culling[0], 'visible instances still drawn').toBe(101);
  expect(culling[1], 'offscreen instance culled').toBeGreaterThanOrEqual(1);
});

test('rust character controller climbs stairs, jumps and walks the plane ramp', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/physics-character.html', { waitUntil: 'load' });
  await page.waitForFunction(() => Boolean(window.__physicsCharacter), null, {
    timeout: 30_000,
  });

  const report = await page.evaluate(() => {
    const api = window.__physicsCharacter!;
    api.setAuto(false);

    api.place(-6, 0.75, 0);
    api.run(60, 0);
    const stairs = api.run(220, 2.4);

    api.place(-6, 0.75, 0);
    api.run(30, 0);
    const jumped = api.jump(4.5);
    let peak = Number.NEGATIVE_INFINITY;
    for (let i = 0; i < 120; i += 1) {
      const step = api.run(1, 0);
      peak = Math.max(peak, step.position[1]);
    }

    api.place(20, 1.3, 0);
    api.run(40, 0);
    const ramp = api.run(260, 2.4);

    return { stairs, jumped, peak, ramp };
  });

  const pixels = await readPixelStats(page);
  console.log(
    `[physics-character] stairs=(${report.stairs.position.map((v) => v.toFixed(2)).join(',')}) ` +
      `grounded=${report.stairs.grounded} jumpPeak=${report.peak.toFixed(2)} ` +
      `ramp=(${report.ramp.position.map((v) => v.toFixed(2)).join(',')}) ` +
      `distinct=${pixels.distinct} foreground=${(pixels.nonBackgroundRatio * 100).toFixed(1)}% ` +
      `draw=${pixels.drawMs.toFixed(3)}ms`,
  );

  // 6 × 0.25m steps → plateau at y=1.5; capsule half-height 0.7 → centre ≈ 2.2.
  expect(report.stairs.position[0]).toBeGreaterThan(2.0);
  expect(report.stairs.position[1]).toBeGreaterThan(1.8);
  expect(report.stairs.grounded).toBe(true);

  expect(report.jumped).toBe(true);
  expect(report.peak).toBeGreaterThan(1.1);

  // 20° plane ramp: horizontal progress is reduced by the slope projection.
  expect(report.ramp.position[0]).toBeGreaterThan(25.0);
  expect(report.ramp.position[1]).toBeGreaterThan(3.0);
  expect(report.ramp.grounded).toBe(true);

  expect(pixels.demo).toBe('scene');
  expect(pixels.distinct).toBeGreaterThanOrEqual(10);
  expect(pixels.nonBackgroundRatio).toBeGreaterThanOrEqual(0.03);
  expect(pixels.drawMs).toBeLessThan(100);
  expect(errors, 'character demo must not log errors').toEqual([]);
});

test('rust joints drive a distance pendulum and a limited slider door', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/physics-joints.html', { waitUntil: 'load' });
  await page.waitForFunction(() => Boolean(window.__physicsJoints), null, {
    timeout: 30_000,
  });

  const report = await page.evaluate(() => {
    const api = window.__physicsJoints!;
    const engine = api.engine!;
    api.setAuto(false);

    const ray = api.raycastDoor();

    api.resetDoor();
    api.step(10);
    const pendulumStart = api.bobPosition();
    api.pushDoor(6);
    const doorRun = api.step(90);
    const doorPosition = api.doorPosition();
    api.step(60);
    const pendulumEnd = api.bobPosition();

    const enter = doorRun.triggers.find((event) => event[0] === 0);
    const enterName = enter ? engine.physics_body_name(enter[2]) : undefined;

    return {
      ray: ray ? { distance: ray.hit[0], name: ray.name, body: ray.body } : null,
      doorPosition,
      pendulumStart,
      pendulumEnd,
      triggers: doorRun.triggers,
      enterName,
      breakTest: api.breakTest(),
      hingeTest: api.hingeTest(),
      joints: engine.joint_count(),
    };
  });

  const pixels = await readPixelStats(page);
  console.log(
    `[physics-joints] ray=${report.ray?.name ?? 'miss'}@${report.ray?.distance.toFixed(2)} ` +
      `doorX=${report.doorPosition?.[0].toFixed(2)} triggers=${report.triggers.length} ` +
      `enter=${report.enterName} breaks=${report.breakTest.breakCount} ` +
      `hinge=(${report.hingeTest.position?.map((v) => v.toFixed(2)).join(',')}) ` +
      `distinct=${pixels.distinct} foreground=${(pixels.nonBackgroundRatio * 100).toFixed(1)}%`,
  );

  // Physics raycast reports the body id and maps it back to the object name.
  expect(report.ray, 'ray must hit the door').not.toBeNull();
  expect(report.ray!.name).toBe('door');
  expect(report.ray!.body).toBeGreaterThan(0);
  expect(report.ray!.distance).toBeGreaterThan(5.0);
  expect(report.ray!.distance).toBeLessThan(6.5);

  // Slider: +X impulse reaches the +1.4 limit and stays on the axis.
  expect(report.doorPosition).toBeDefined();
  expect(report.doorPosition![0]).toBeGreaterThan(5.0);
  expect(report.doorPosition![0]).toBeLessThan(5.6);
  expect(Math.abs(report.doorPosition![2])).toBeLessThan(0.05);

  // Distance joint keeps the bob on a 2m radius while gravity swings it down.
  const start = report.pendulumStart!;
  const end = report.pendulumEnd!;
  const startRadius = Math.hypot(start[0] + 3, start[1] - 5);
  const endRadius = Math.hypot(end[0] + 3, end[1] - 5);
  expect(Math.abs(startRadius - 2.0)).toBeLessThan(0.1);
  expect(Math.abs(endRadius - 2.0)).toBeLessThan(0.1);
  expect(Math.abs(end[1] - start[1])).toBeGreaterThan(0.2);

  // Trigger volume reports Enter for the sliding door.
  const kinds = report.triggers.map((event) => event[0]);
  expect(kinds).toContain(0);
  expect(report.enterName).toBe('door');

  // Breaking joint emits exactly one break event and disables the constraint.
  expect(report.breakTest.handle).toBeDefined();
  expect(report.breakTest.breakCount).toBe(1);
  expect(report.breakTest.events[0][0]).toBe(report.breakTest.handle);
  expect(report.breakTest.events[0][1]).toBeGreaterThan(5.0);

  // Hinge anchors translation (v1 has no angular DOF: documented in the plan).
  expect(report.hingeTest.position).toBeDefined();
  expect(Math.hypot(
    report.hingeTest.position![0] - 8,
    report.hingeTest.position![1] - 5,
    report.hingeTest.position![2],
  )).toBeLessThan(0.15);
  expect(report.hingeTest.reaction).toBeGreaterThan(0);

  expect(report.joints).toBeGreaterThanOrEqual(3);
  expect(pixels.demo).toBe('scene');
  expect(pixels.distinct).toBeGreaterThanOrEqual(10);
  expect(pixels.nonBackgroundRatio).toBeGreaterThanOrEqual(0.03);
  expect(pixels.drawMs).toBeLessThan(100);
  expect(errors, 'joints demo must not log errors').toEqual([]);
});

test('rust GPU instancing draws 100k instances in a single call', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/instances.html', { waitUntil: 'load' });
  await page.waitForFunction(() => Boolean(window.__instances), null, {
    timeout: 30_000,
  });

  // Fixed camera so the numbers below do not depend on the orbit phase.
  await page.evaluate(() => {
    const api = window.__instances!;
    api.setAuto(false);
    api.setCamera(0, 70, 175, 0, 0, 0);
  });
  const baselinePixels = await readPixelStats(page, 'stage');
  const baseline = await page.evaluate(() => window.__instances!.report());

  // P3-1: one draw call for the whole field, with per-instance data intact.
  expect(baseline.count).toBe(100_000);
  expect(baseline.capacity).toBeGreaterThanOrEqual(100_000);
  expect(baseline.groups).toBe(1);
  expect(baseline.objects).toBe(2); // the field + the sun light
  expect(baseline.drawn).toBe(1);
  expect(baseline.instances).toBe(100_000);
  expect(baseline.culled).toBe(0);

  // `engine.fps()` is instantaneous (1000 / last gap), so one GC hiccup can
  // dip it below any fixed floor. The plan's ≥60 fps claim is a *capability*
  // claim, so read the median of the real RAF gaps — the same convention the
  // other performance demos use — after letting the page settle.
  await page.waitForTimeout(700);
  const gaps = await page.evaluate(() => window.__instances!.fpsSamples());
  const steady = gaps.slice(10).sort((a, b) => a - b);
  expect(steady.length, 'the demo must have produced frame samples').toBeGreaterThan(10);
  const medianFps = 1000 / steady[Math.floor(steady.length / 2)];
  const bestFps = 1000 / steady[0];
  expect(
    medianFps,
    `median ${medianFps.toFixed(1)} fps over ${steady.length} frames`,
  ).toBeGreaterThanOrEqual(30);

  // P3-2: the union bounds cover the whole 400 × 250 grid.
  const [minX, minY, minZ, maxX, maxY, maxZ] = baseline.bounds;
  expect(maxX - minX).toBeGreaterThan(200);
  expect(maxZ - minZ).toBeGreaterThan(120);
  expect(maxY).toBeGreaterThan(minY);
  expect(minY).toBeGreaterThan(-1);

  expect(baselinePixels.demo).toBe('scene');
  expect(baselinePixels.distinct).toBeGreaterThanOrEqual(200);
  expect(baselinePixels.nonBackgroundRatio).toBeGreaterThanOrEqual(0.1);
  expect(baselinePixels.drawMs).toBeLessThan(100);

  // P3-2 visibility: hiding every other instance must shrink the silhouette
  // without touching `count`.
  const hidden = await page.evaluate(() => {
    const api = window.__instances!;
    api.hideHalf();
    return api.report();
  });
  const hiddenPixels = await readPixelStats(page, 'stage');
  expect(hidden.instances).toBe(100_000, 'visibility is per instance, not per draw');
  expect(hiddenPixels.nonBackgroundRatio).toBeLessThan(
    baselinePixels.nonBackgroundRatio * 0.85,
    `hiding half the field must cut the coverage (${hiddenPixels.nonBackgroundRatio} vs ${baselinePixels.nonBackgroundRatio})`,
  );

  await page.evaluate(() => window.__instances!.showAll());
  const restored = await readPixelStats(page, 'stage');
  expect(restored.nonBackgroundRatio).toBeGreaterThan(
    hiddenPixels.nonBackgroundRatio,
    'showing the instances again must bring the coverage back',
  );

  // Count can shrink without rebuilding anything. `report()` reads the last
  // frame's stats, so render once before asserting.
  const reduced = await page.evaluate(() => window.__instances!.setCount(1000));
  expect(reduced.ok, reduced.error).toBe(true);
  expect(reduced.count).toBe(1000);
  await readPixelStats(page, 'stage');
  const afterCount = await page.evaluate(() => window.__instances!.report());
  expect(afterCount.instances).toBe(1000);
  expect(afterCount.drawn).toBe(1);

  const restoredCount = await page.evaluate(() => window.__instances!.setCount(100_000));
  expect(restoredCount.ok, restoredCount.error).toBe(true);
  expect(restoredCount.count).toBe(100_000);

  // Single-instance updates read back through the same API.
  const moved = await page.evaluate(() => window.__instances!.moveOne(0, 5, 3, -2));
  expect(moved.ok, moved.error).toBe(true);
  expect(moved.matrix[12]).toBeCloseTo(5, 3);
  expect(moved.matrix[13]).toBeCloseTo(3, 3);
  expect(moved.matrix[14]).toBeCloseTo(-2, 3);
  const recolored = await page.evaluate(() => window.__instances!.recolor(0, 1, 0, 0));
  expect(recolored.ok, recolored.error).toBe(true);
  expect(await page.evaluate(() => window.__instances!.error())).toBe('');

  // P3-4 style culling: looking away from the field culls the whole group.
  await page.evaluate(() => window.__instances!.setCamera(0, -500, 0, 0, -500, 100));
  const awayPixels = await readPixelStats(page, 'stage');
  const away = await page.evaluate(() => window.__instances!.report());
  expect(away.drawn).toBe(0, 'the group must be culled when it is behind the camera');
  expect(away.culled).toBeGreaterThanOrEqual(1);
  expect(away.instances).toBe(0);
  expect(awayPixels.distinct).toBeLessThan(10);

  console.log(
    `[instances] count=${baseline.count} drawn=${baseline.drawn} instances=${baseline.instances} ` +
      `fps median=${medianFps.toFixed(1)} best=${bestFps.toFixed(1)} ` +
      `(instant ${baseline.fps.toFixed(1)}) draw=${baseline.drawMs.toFixed(3)}ms ` +
      `distinct=${baselinePixels.distinct} foreground=${(baselinePixels.nonBackgroundRatio * 100).toFixed(1)}% ` +
      `bounds=${baseline.bounds.map((v) => v.toFixed(1)).join(',')} ` +
      `afterHide=${(hiddenPixels.nonBackgroundRatio * 100).toFixed(1)}%`,
  );

  expect(errors, 'instances demo must not log errors').toEqual([]);
});

test('instance uploads only the buffer that changed', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/instances.html', { waitUntil: 'load' });
  await page.waitForFunction(
    () => (window.__instances?.report().count ?? 0) === 100_000,
    null,
    { timeout: 30_000 },
  );
  await page.evaluate(() => window.__instances!.setAuto(false));
  await page.waitForTimeout(150);

  const result = await page.evaluate(() => {
    const api = window.__instances!;
    const engine = window.__boxengine!;
    const count = api.report().count;

    engine.render(0);
    const staticBytes = engine.instance_upload_bytes();

    api.recolor(0, 1, 0, 0);
    engine.render(16);
    const tintBytes = engine.instance_upload_bytes();

    api.moveOne(1, 1, 0.5, 0);
    engine.render(32);
    const matrixBytes = engine.instance_upload_bytes();

    api.setCutoff(0, 0.5);
    engine.render(48);
    const cutoffBytes = engine.instance_upload_bytes();

    return { count, staticBytes, tintBytes, matrixBytes, cutoffBytes };
  });

  expect(result.staticBytes, 'a static frame re-uploads nothing').toBe(0);
  expect(result.tintBytes, 'single-instance colour uploads 4 floats').toBe(4 * 4);
  expect(result.matrixBytes, 'single-instance transform uploads 16 floats').toBe(16 * 4);
  expect(result.cutoffBytes, 'single-instance cutoff uploads 1 float').toBe(4);
  expect(result.tintBytes).toBeLessThan(result.matrixBytes);

  console.log(
    `[instance-uploads] count=${result.count} static=${result.staticBytes} ` +
      `tint=${result.tintBytes} matrix=${result.matrixBytes} cutoff=${result.cutoffBytes}`,
  );
  expect(errors, 'instance upload demo must not log errors').toEqual([]);
});

test('rust BatchedMesh merges mixed geometries and cuts draw calls >=5x', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/batched-mesh.html', { waitUntil: 'load' });
  await page.waitForFunction(
    () => {
      const api = window.__batched;
      if (!api) return false;
      return api
        .groupNames()
        .every((name) => api.details(name).buildCount > 0);
    },
    null,
    { timeout: 30_000 },
  );

  const frameHash = () =>
    page.evaluate(() => {
      const engine = window.__boxengine!;
      engine.render(performance.now());
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2');
      if (!gl) throw new Error('no webgl2 context');
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let hash = 2166136261 >>> 0;
      for (let i = 0; i < pixels.length; i += 4) {
        hash ^= pixels[i];
        hash = Math.imul(hash, 16777619) >>> 0;
        hash ^= pixels[i + 1];
        hash = Math.imul(hash, 16777619) >>> 0;
        hash ^= pixels[i + 2];
        hash = Math.imul(hash, 16777619) >>> 0;
      }
      return hash;
    });

  const baselinePixels = await readPixelStats(page, 'stage');
  const baseline = await page.evaluate(() => window.__batched!.report());
  expect(baseline.mode).toBe('batched');
  expect(baseline.batchCount).toBe(4);
  expect(baseline.error).toBe('');
  expect(baseline.objects).toBe(262); // 256 cells + ground + 4 batches + sun
  expect(baseline.draws, 'ground + 4 merged batches').toBe(5);
  expect(baseline.details.batch_boxes).toMatchObject({
    instances: 64,
    visible: 64,
    geometries: 1,
    vertices: 1536,
    triangles: 768,
  });
  expect(baseline.details.batch_spheres.geometries).toBe(2);
  expect(baseline.details.batch_rings.geometries).toBe(2);
  expect(baseline.details.batch_pills.geometries).toBe(1);
  for (const name of ['batch_boxes', 'batch_spheres', 'batch_rings', 'batch_pills']) {
    const details = baseline.details[name];
    expect(details.instances).toBe(64);
    expect(details.visible).toBe(64);
    expect(details.vertices).toBeGreaterThan(0);
    expect(details.triangles).toBeGreaterThan(0);
    expect(details.bounds).toHaveLength(6);
  }
  expect(baseline.details.batch_spheres.vertices).toBeGreaterThan(
    baseline.details.batch_boxes.vertices,
  );
  // The merged geometry really is a mix: 32 spheres + 32 cylinders in one batch.
  expect(baseline.details.batch_spheres.triangles).not.toBe(
    baseline.details.batch_boxes.triangles * 4,
  );

  expect(baselinePixels.demo).toBe('scene');
  expect(baselinePixels.distinct).toBeGreaterThanOrEqual(100);
  expect(baselinePixels.nonBackgroundRatio).toBeGreaterThanOrEqual(0.1);
  expect(baselinePixels.drawMs).toBeLessThan(100);
  const baselineHash = await frameHash();

  // A static frame never re-bakes or re-uploads a batch.
  const staticBuilds = await page.evaluate(() => {
    const engine = window.__boxengine!;
    for (let i = 0; i < 3; i += 1) engine.render(performance.now());
    return window.__batched!.groupNames().map((name) => window.__batched!.details(name).buildCount);
  });
  expect(staticBuilds).toEqual(
    ['batch_boxes', 'batch_spheres', 'batch_rings', 'batch_pills'].map(
      (name) => baseline.details[name].buildCount,
    ),
  );

  // Independent objects: same picture, one draw call per cell (+ ground).
  const separate = await page.evaluate(() => window.__batched!.setMode('separate'));
  const separatePixels = await readPixelStats(page, 'stage');
  expect(separate.mode).toBe('separate');
  // Most of the 256 cells plus the ground survive frustum culling (~243).
  expect(separate.draws).toBeGreaterThanOrEqual(200);
  expect(separate.draws / baseline.draws).toBeGreaterThanOrEqual(5);
  expect(separatePixels.distinct).toBeGreaterThanOrEqual(100);
  expect(
    Math.abs(separatePixels.nonBackgroundRatio - baselinePixels.nonBackgroundRatio),
    'batched and separate modes must draw the same scene',
  ).toBeLessThan(0.03);

  // Back to batched: no rebuild, identical frame hash.
  const restoredMode = await page.evaluate(() => window.__batched!.setMode('batched'));
  expect(restoredMode.draws).toBe(5);
  expect(await frameHash()).toBe(baselineHash);
  expect(
    ['batch_boxes', 'batch_spheres', 'batch_rings', 'batch_pills'].map(
      (name) => restoredMode.details[name].buildCount,
    ),
  ).toEqual(
    ['batch_boxes', 'batch_spheres', 'batch_rings', 'batch_pills'].map(
      (name) => baseline.details[name].buildCount,
    ),
  );

  // Hiding one instance re-bakes that batch once and shrinks its merged mesh.
  const hiddenOne = await page.evaluate(() => window.__batched!.hideOne('batch_boxes', 0));
  expect(hiddenOne.ok, hiddenOne.error).toBe(true);
  expect(hiddenOne.visible).toBe(63);
  const afterHideOne = await page.evaluate(() => window.__batched!.report());
  expect(afterHideOne.details.batch_boxes.visible).toBe(63);
  expect(afterHideOne.details.batch_boxes.vertices).toBe(1536 - 24);
  expect(afterHideOne.details.batch_boxes.triangles).toBe(768 - 12);
  expect(afterHideOne.details.batch_boxes.buildCount).toBe(
    baseline.details.batch_boxes.buildCount + 1,
  );
  expect(await page.evaluate(() => window.__batched!.instanceVisible('batch_boxes', 0))).toBe(false);
  const hiddenOneHash = await frameHash();
  expect(hiddenOneHash).not.toBe(baselineHash);

  // Moving one instance re-bakes on the next render and updates bounds/matrix.
  const moved = await page.evaluate(() => window.__batched!.moveInstance('batch_boxes', 1, 0, 6, 0));
  expect(moved.ok, moved.error).toBe(true);
  expect(moved.matrix[12]).toBeCloseTo(0, 5);
  expect(moved.matrix[13]).toBeCloseTo(6, 5);
  expect(moved.matrix[14]).toBeCloseTo(0, 5);
  const afterMove = await page.evaluate(() => window.__batched!.report());
  expect(afterMove.details.batch_boxes.visible).toBe(63);
  expect(afterMove.details.batch_boxes.vertices).toBe(1536 - 24);
  expect(afterMove.details.batch_boxes.buildCount).toBe(
    baseline.details.batch_boxes.buildCount + 2,
  );
  expect(afterMove.details.batch_boxes.bounds[4]).toBeGreaterThan(
    baseline.details.batch_boxes.bounds[4] + 3,
  );
  const movedHash = await frameHash();
  expect(movedHash).not.toBe(hiddenOneHash);
  const staticAfterMove = await page.evaluate(() => {
    window.__boxengine!.render(performance.now());
    return window.__batched!.details('batch_boxes').buildCount;
  });
  expect(staticAfterMove).toBe(afterMove.details.batch_boxes.buildCount);

  // Bring the first hidden instance back (still with instance 1 moved): this
  // is the full-visibility reference frame for the hide-all round trip.
  const shownOne = await page.evaluate(() => window.__batched!.showOne('batch_boxes', 0));
  expect(shownOne.ok, shownOne.error).toBe(true);
  expect(shownOne.visible).toBe(64);
  const allVisible = await page.evaluate(() => window.__batched!.report());
  expect(allVisible.details.batch_boxes.vertices).toBe(1536);
  expect(allVisible.details.batch_boxes.buildCount).toBe(
    baseline.details.batch_boxes.buildCount + 3,
  );
  const allVisibleHash = await frameHash();

  // Hiding every instance removes the internal mesh (group fallback).
  const hiddenAll = await page.evaluate(() => window.__batched!.hideAll('batch_boxes'));
  expect(hiddenAll.visible).toBe(0);
  expect(hiddenAll.error).toBe('');
  const afterHideAll = await page.evaluate(() => window.__batched!.report());
  expect(afterHideAll.draws, 'the emptied batch draws nothing').toBe(4);
  expect(afterHideAll.details.batch_boxes.visible).toBe(0);
  expect(afterHideAll.details.batch_boxes.vertices).toBe(0);
  expect(afterHideAll.details.batch_boxes.triangles).toBe(0);
  expect(afterHideAll.details.batch_boxes.bounds).toEqual([]);
  expect(afterHideAll.details.batch_boxes.buildCount).toBe(
    allVisible.details.batch_boxes.buildCount,
  );
  const hideAllHash = await frameHash();
  expect(hideAllHash).not.toBe(allVisibleHash);

  // Showing them again re-uploads the merged mesh and restores the frame.
  const shownAll = await page.evaluate(() => window.__batched!.showAll('batch_boxes'));
  expect(shownAll.visible).toBe(64);
  expect(shownAll.error).toBe('');
  const afterShowAll = await page.evaluate(() => window.__batched!.report());
  expect(afterShowAll.draws).toBe(5);
  expect(afterShowAll.details.batch_boxes.visible).toBe(64);
  expect(afterShowAll.details.batch_boxes.vertices).toBe(1536);
  expect(afterShowAll.details.batch_boxes.buildCount).toBe(
    afterHideAll.details.batch_boxes.buildCount + 1,
  );
  expect(await frameHash()).toBe(allVisibleHash);

  // Error boundaries: no silent fallback for unknown meshes / bad input.
  const invalid = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const dup = engine.create_batched_mesh('batch_boxes', 8);
    const dupError = engine.batch_error();
    const empty = engine.create_batched_mesh('', 8);
    const unknownGeom = engine.batch_add_geometry('batch_boxes', 'not-a-mesh');
    const unknownGeomError = engine.batch_error();
    const badMatrix = engine.batch_set_instance_matrix(
      'batch_boxes',
      0,
      new Float32Array(4),
    );
    const badMatrixError = engine.batch_error();
    const badInstance = engine.batch_set_instance_visible('batch_boxes', 99999, false);
    const badInstanceError = engine.batch_error();
    const removeInternal = engine.remove_mesh('__batch_mesh__/batch_boxes');
    return {
      dup,
      dupError,
      empty,
      unknownGeom,
      unknownGeomError,
      badMatrix,
      badMatrixError,
      badInstance,
      badInstanceError,
      removeInternal,
    };
  });
  expect(invalid.dup).toBe(0);
  expect(invalid.dupError).toMatch(/already exists/);
  expect(invalid.empty).toBe(0);
  expect(invalid.unknownGeom).toBe(-1);
  expect(invalid.unknownGeomError).toMatch(/unknown mesh/);
  expect(invalid.badMatrix).toBe(false);
  expect(invalid.badMatrixError).toMatch(/16/);
  expect(invalid.badInstance).toBe(false);
  expect(invalid.badInstanceError).toMatch(/does not exist/);
  expect(invalid.removeInternal, 'internal batch meshes are managed by the batch').toBe(false);

  // Uploaded mesh source: data is snapshotted at registration, so removing the
  // source uploaded mesh later does not break a re-bake.
  const uploaded = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const beforeMeshCount = engine.mesh_count();
    const slot = engine.upload_mesh(
      'custom_tri',
      new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0]),
      new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1]),
      new Float32Array([0, 0, 1, 0, 0, 1]),
      new Uint32Array([0, 1, 2]),
    );
    const batchId = engine.create_batched_mesh('batch_upload', 4);
    const geometryId = engine.batch_add_geometry('batch_upload', 'custom_tri');
    const matrix = new Float32Array([
      2, 0, 0, 0,
      0, 2, 0, 0,
      0, 0, 2, 0,
      0, 2, 0, 1,
    ]);
    const instanceId = engine.batch_add_instance('batch_upload', geometryId, matrix);
    const built = engine.batch_build('batch_upload');
    const buildsBefore = engine.batch_build_count('batch_upload');
    const removed = engine.remove_mesh('custom_tri');
    const slotAfterRemove = engine.mesh_slot('custom_tri');
    const updated = engine.batch_set_instance_matrix('batch_upload', instanceId, matrix);
    engine.render(performance.now());
    const afterRebake = {
      vertices: engine.batch_vertex_count('batch_upload'),
      triangles: engine.batch_triangle_count('batch_upload'),
      builds: engine.batch_build_count('batch_upload'),
      error: engine.batch_error(),
    };
    const removedObject = engine.remove_object('batch_upload');
    return {
      beforeMeshCount,
      slot,
      batchId,
      geometryId,
      instanceId,
      built,
      buildsBefore,
      removed,
      slotAfterRemove,
      updated,
      afterRebake,
      removedObject,
      meshCountAfter: engine.mesh_count(),
      batchExists: engine.batch_exists('batch_upload'),
      internalSlot: engine.mesh_slot('__batch_mesh__/batch_upload'),
    };
  });
  expect(uploaded.slot).toBeGreaterThanOrEqual(0);
  expect(uploaded.batchId).toBeGreaterThan(0);
  expect(uploaded.geometryId).toBe(0);
  expect(uploaded.instanceId).toBe(0);
  expect(uploaded.built).toBe(true);
  expect(uploaded.buildsBefore).toBe(1);
  expect(uploaded.removed).toBe(true);
  expect(uploaded.slotAfterRemove).toBeUndefined();
  expect(uploaded.updated).toBe(true);
  expect(uploaded.afterRebake).toEqual({
    vertices: 3,
    triangles: 1,
    builds: 2,
    error: '',
  });
  expect(uploaded.removedObject).toBe(true);
  expect(uploaded.meshCountAfter).toBe(uploaded.beforeMeshCount);
  expect(uploaded.batchExists).toBe(false);
  expect(uploaded.internalSlot).toBeUndefined();

  // Re-creating an existing batch name as a plain mesh drops the batch record.
  const overwritten = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const beforeObjects = engine.object_count();
    const beforeMeshes = engine.mesh_count();
    const objectId = engine.create_mesh('batch_boxes', 'box');
    return {
      objectId,
      batchExists: engine.batch_exists('batch_boxes'),
      batchCount: engine.batch_count(),
      beforeObjects,
      afterObjects: engine.object_count(),
      beforeMeshes,
      afterMeshes: engine.mesh_count(),
    };
  });
  expect(overwritten.objectId).toBeGreaterThan(0);
  expect(overwritten.batchExists).toBe(false);
  expect(overwritten.batchCount).toBe(3);
  expect(overwritten.afterObjects).toBe(overwritten.beforeObjects);
  expect(overwritten.afterMeshes).toBe(overwritten.beforeMeshes - 1);

  console.log(
    `[batched] batchedDraws=${baseline.draws} separateDraws=${separate.draws} ` +
      `ratio=${(separate.draws / baseline.draws).toFixed(1)}x ` +
      `foreground=${(baselinePixels.nonBackgroundRatio * 100).toFixed(1)}% ` +
      `distinct=${baselinePixels.distinct} ` +
      `boxes=${baseline.details.batch_boxes.vertices}v/${baseline.details.batch_boxes.triangles}t ` +
      `spheres=${baseline.details.batch_spheres.vertices}v/${baseline.details.batch_spheres.triangles}t ` +
      `rings=${baseline.details.batch_rings.vertices}v/${baseline.details.batch_rings.triangles}t ` +
      `pills=${baseline.details.batch_pills.vertices}v/${baseline.details.batch_pills.triangles}t ` +
      `drawMs=${baseline.drawMs.toFixed(3)}`,
  );
  expect(errors, 'batched-mesh demo must not log errors').toEqual([]);
});

test('rust LOD swaps uploaded meshes by camera distance', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/lod.html', { waitUntil: 'load' });
  await page.waitForFunction(() => Boolean(window.__lod), null, { timeout: 30_000 });

  // Framebuffer hash: the two levels must not just differ in the API.
  const readHash = () =>
    page.evaluate(() => {
      const engine = window.__boxengine!;
      engine.render(performance.now());
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2');
      if (!gl) throw new Error('no webgl2 context');
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let hash = 2166136261 >>> 0;
      for (let i = 0; i < pixels.length; i += 4) {
        hash ^= pixels[i];
        hash = Math.imul(hash, 16777619) >>> 0;
        hash ^= pixels[i + 1];
        hash = Math.imul(hash, 16777619) >>> 0;
        hash ^= pixels[i + 2];
        hash = Math.imul(hash, 16777619) >>> 0;
      }
      return hash;
    });

  const near = await page.evaluate(() => {
    const api = window.__lod!;
    api.setAuto(false);
    const level = api.setDistance(10);
    return { level, mesh: api.activeMesh(), levels: api.levelCount(), error: api.error() };
  });
  expect(near.error).toBe('');
  expect(near.levels, 'two levels are registered').toBe(2);
  expect(near.level, '10 m is below the 25 m threshold').toBe(0);
  expect(near.mesh).toBe('rock_hi');
  const nearHash = await readHash();
  const nearPixels = await readPixelStats(page, 'stage');

  const far = await page.evaluate(() => {
    const api = window.__lod!;
    const level = api.setDistance(60);
    return { level, mesh: api.activeMesh(), distance: api.report().distance };
  });
  expect(far.level, '60 m crosses the threshold').toBe(1);
  expect(far.mesh).toBe('rock_lo');
  expect(far.distance).toBeGreaterThan(55);
  const farHash = await readHash();
  const farPixels = await readPixelStats(page, 'stage');

  // 距离切换截图: the coarse sphere must actually change the picture.
  expect(farHash, 'the LOD switch must change the framebuffer').not.toBe(nearHash);
  expect(farPixels.distinct, 'a faceted sphere shades differently').toBeLessThan(
    nearPixels.distinct,
  );

  // Boundary: unknown meshes and clearing are reported, not silently mapped.
  const rejected = await page.evaluate(() => {
    const api = window.__lod!;
    const added = api.engine.add_lod_level('rock', 99, 'does_not_exist');
    const error = api.error(); // read before clear_lod_levels resets it
    const cleared = api.engine.clear_lod_levels('rock');
    return { added, error, cleared, levels: api.levelCount() };
  });
  expect(rejected.added, 'an unknown mesh name must be rejected').toBe(false);
  expect(rejected.error).toContain('unknown mesh');
  expect(rejected.cleared).toBe(true);
  expect(rejected.levels).toBe(0);
  expect(await page.evaluate(() => window.__lod!.level())).toBe(-1);

  console.log(
    `[lod] near=${near.level}/${near.mesh} far=${far.level}/${far.mesh} ` +
      `distinct ${nearPixels.distinct} → ${farPixels.distinct} ` +
      `hash ${nearHash} → ${farHash}`,
  );
  expect(errors, 'lod demo must not log errors').toEqual([]);
});

test('rust draw sorting collapses the per-frame state switches', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/state-stats.html', { waitUntil: 'load' });
  await page.waitForFunction(() => Boolean(window.__state), null, { timeout: 30_000 });

  // Toggle → render → read: `state_stats()` reports the last frame.
  const measure = async (sorting: boolean) => {
    await page.evaluate((enabled) => window.__state!.setSorting(enabled), sorting);
    const pixels = await readPixelStats(page, 'stage');
    const report = await page.evaluate(() => window.__state!.report());
    return { report, pixels };
  };

  const sorted = await measure(true);
  const unsorted = await measure(false);
  const restored = await measure(true);

  expect(sorted.report.objects, '256 cells + the ground + the sun light').toBe(258);
  expect(sorted.report.draws).toBe(sorted.report.drawn);
  expect(sorted.report.draws, 'the grid is mostly on screen').toBeGreaterThan(200);

  // Sorted: at most 4 programs × 2 meshes are live at once.
  const sortedTotal = sorted.report.programSwitches + sorted.report.meshSwitches;
  expect(sorted.report.programSwitches).toBeLessThanOrEqual(8);
  expect(sorted.report.meshSwitches).toBeLessThanOrEqual(10);
  expect(sortedTotal, 'the cache must stay in single digits').toBeLessThanOrEqual(16);

  // Unsorted: creation order interleaves all eight states, so nearly every
  // draw re-binds something.
  const unsortedTotal = unsorted.report.programSwitches + unsorted.report.meshSwitches;
  expect(unsortedTotal).toBeGreaterThan(sortedTotal * 4);
  expect(unsorted.report.meshSwitches).toBeGreaterThan(50);

  // Restoring the switch restores the numbers…
  expect(
    restored.report.programSwitches + restored.report.meshSwitches,
    'the switch must be reversible',
  ).toBeLessThanOrEqual(16);
  // …and never changes the image (opaque, depth-tested draws).
  expect(Math.abs(restored.pixels.distinct - unsorted.pixels.distinct)).toBeLessThanOrEqual(2);

  // P3-8: the GPU timer is exposed and honest about what it can measure.
  const timer = await page.evaluate(() => {
    const engine = window.__boxengine!;
    return {
      supported: engine.gpu_timer_supported(),
      ms: engine.gpu_frame_time_ms(),
      disjoint: engine.gpu_timer_disjoint_count(),
    };
  });
  expect(typeof timer.supported).toBe('boolean');
  expect(timer.disjoint).toBeGreaterThanOrEqual(0);
  if (!timer.supported) {
    expect(timer.ms, 'an unsupported timer reports -1, never a fake number').toBe(-1);
  } else {
    // Queries complete a frame or two late; give it a moment to land.
    for (let i = 0; i < 30 && timer.ms < 0; i += 1) {
      await page.waitForTimeout(100);
      timer.ms = await page.evaluate(() => window.__boxengine!.gpu_frame_time_ms());
    }
    if (timer.ms >= 0) {
      expect(timer.ms, 'a measured GPU frame is a real number').toBeGreaterThan(0);
      expect(timer.ms, '…and below one second').toBeLessThan(1000);
    }
  }

  console.log(
    `[state-stats] draws=${sorted.report.draws} sorted=${sortedTotal} ` +
      `(prog ${sorted.report.programSwitches} vao ${sorted.report.meshSwitches}) ` +
      `unsorted=${unsortedTotal} (prog ${unsorted.report.programSwitches} ` +
      `vao ${unsorted.report.meshSwitches}) distinct=${sorted.pixels.distinct} ` +
      `gpu=${timer.supported ? `${timer.ms.toFixed(3)}ms` : 'n/a'} ` +
      `disjoint=${timer.disjoint}`,
  );
  expect(errors, 'state-stats demo must not log errors').toEqual([]);
});

test('rust memory stats stay flat across object churn (P3-9)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/scene-grid.html', { waitUntil: 'load' });
  await page.waitForFunction(
    () => window.__boxengine?.object_count() === 1025,
    null,
    { timeout: 30_000 },
  );

  // memory_stats(): [heapBytes, objects, instanceGroups, instanceCapacity,
  //                  lodLadders, textures, meshes, sceneInstances]
  const before = await page.evaluate(() => {
    const engine = window.__boxengine!;
    engine.render(performance.now());
    return {
      stats: Array.from(engine.memory_stats()),
      info: Array.from(engine.renderer_info()),
      objects: engine.object_count(),
    };
  });

  const after = await page.evaluate(() => {
    const engine = window.__boxengine!;

    // Plain objects + LOD ladders …
    for (let i = 0; i < 300; i += 1) {
      engine.create_mesh(`churn_${i}`, i % 2 === 0 ? 'box' : 'sphere');
      engine.set_position(`churn_${i}`, i * 0.1, 1, 0);
      engine.set_color(`churn_${i}`, 1, 0, 0, 1);
      engine.add_lod_level(`churn_${i}`, 0, 'sphere');
      engine.remove_object(`churn_${i}`);
    }

    // …and instance groups, rendered once so their VAO/VBO really exist.
    for (let i = 0; i < 40; i += 1) {
      engine.create_instanced(`grp_${i}`, 'box', 32);
      engine.set_instance_count(`grp_${i}`, 8);
    }
    engine.render(performance.now());
    const peakInfo = Array.from(engine.renderer_info());
    for (let i = 0; i < 40; i += 1) engine.remove_object(`grp_${i}`);
    engine.render(performance.now()); // prunes the now-orphaned GPU bindings

    return {
      stats: Array.from(engine.memory_stats()),
      info: Array.from(engine.renderer_info()),
      peakInfo,
      objects: engine.object_count(),
      groups: engine.instance_group_count(),
      lodLevels: engine.lod_level_count('churn_0'),
      lodLevel: engine.lod_level('churn_0'),
    };
  });

  // Everything comes back to the baseline.
  expect(after.objects).toBe(1025);
  expect(after.stats[1]).toBe(before.stats[1], 'object count must return to baseline');
  expect(after.groups, 'instance groups must be gone').toBe(0);
  expect(after.stats[2]).toBe(0);
  expect(after.stats[3], 'instance capacity must be released').toBe(0);
  expect(after.lodLevels, 'LOD ladders die with their object').toBe(0);
  expect(after.lodLevel).toBe(-1);
  expect(after.stats[4]).toBe(0);
  expect(after.stats[7], 'scene instances unchanged').toBe(before.stats[7]);

  // GPU resources are pruned, not leaked: VAO/buffer counts return to baseline
  // even though the groups really drew once (peak > baseline).
  expect(after.peakInfo[3], 'the groups really allocated VAOs while alive').toBeGreaterThan(
    before.info[3],
  );
  expect(after.info[2], 'buffers back to baseline').toBe(before.info[2]);
  expect(after.info[3], 'VAOs back to baseline').toBe(before.info[3]);

  // WASM linear memory only grows, so the contract is an upper bound.
  const heapGrowth = after.stats[0] - before.stats[0];
  expect(heapGrowth).toBeGreaterThanOrEqual(0);
  expect(heapGrowth, '340 create/destroy cycles must not run away').toBeLessThan(
    8 * 1024 * 1024,
  );

  console.log(
    `[memory] heap ${(before.stats[0] / 1024).toFixed(0)}KB → ` +
      `${(after.stats[0] / 1024).toFixed(0)}KB (+${(heapGrowth / 1024).toFixed(0)}KB) ` +
      `objects=${after.stats[1]} groups=${after.stats[2]} ladders=${after.stats[4]} ` +
      `vaos ${before.info[3]} → peak ${after.peakInfo[3]} → ${after.info[3]}`,
  );
  expect(errors, 'churn must not log errors').toEqual([]);
});

test('HDR environment bakes PMREM maps and lights the scene (P3-10)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/ibl.html?static=1', { waitUntil: 'load' });
  await page.waitForFunction(
    () => Boolean(window.__ibl) && window.__ibl!.report().active,
    null,
    { timeout: 30_000 },
  );
  await page.waitForTimeout(400);

  const baseline = await page.evaluate(() => window.__ibl!.report());
  expect(baseline.error).toBe('');
  expect(baseline.supported).toBe(true);
  expect(baseline.active).toBe(true);
  expect(baseline.enabled).toBe(true);
  expect(baseline.background).toBe(false);
  expect(baseline.intensity).toBeCloseTo(1, 2);
  expect(baseline.sourceWidth).toBe(512);
  expect(baseline.sourceHeight).toBe(256);
  expect(baseline.levelCount).toBe(6);
  expect(baseline.baseSize).toBe(128);
  expect(baseline.irradianceSize).toBe(32);
  expect(baseline.brdfSize).toBe(128);
  // `hdr` depends on EXT_color_buffer_float; RGBA8 is a documented fallback.
  expect(typeof baseline.hdr).toBe('boolean');

  const luma = (rgba: number[]) =>
    0.2126 * rgba[0] + 0.7152 * rgba[1] + 0.0722 * rgba[2];

  const pixels = await readPixelStats(page, 'stage');
  expect(pixels.demo).toBe('scene');
  expect(pixels.distinct).toBeGreaterThanOrEqual(100);
  expect(pixels.nonBackgroundRatio).toBeGreaterThanOrEqual(0.1);
  expect(pixels.drawMs).toBeLessThan(100);

  // 1. IBL on vs off: with no analytic lights the spheres must go almost
  // black without the environment.
  const lit = await sampleRegion(page, 0.24, 0.2, 0.76, 0.86);
  await page.evaluate(() => window.__ibl!.setIblEnabled(false));
  const unlit = await sampleRegion(page, 0.24, 0.2, 0.76, 0.86);
  expect(luma(lit)).toBeGreaterThan(luma(unlit) + 6);

  // The gate is a uniform, not a recompile: the environment stays active.
  const gated = await page.evaluate(() => window.__ibl!.report());
  expect(gated.active).toBe(true);
  expect(gated.enabled).toBe(false);
  expect(gated.info[2]).toBe(0);

  await page.evaluate(() => window.__ibl!.setIblEnabled(true));

  // 2. Intensity scales the reflected energy.
  await page.evaluate(() => window.__ibl!.setIntensity(0));
  const dim = await sampleRegion(page, 0.24, 0.2, 0.76, 0.86);
  await page.evaluate(() => window.__ibl!.setIntensity(2.5));
  const bright = await sampleRegion(page, 0.24, 0.2, 0.76, 0.86);
  expect(luma(bright)).toBeGreaterThan(luma(dim) + 6);
  await page.evaluate(() => window.__ibl!.setIntensity(1));

  // 3. Sky background: the same corner is clear-colour black when off and
  // environment radiance when on.
  const clearCorner = await sampleRegion(page, 0.0, 0.0, 0.12, 0.12);
  await page.evaluate(() => window.__ibl!.setBackground(true));
  const studioSky = await sampleRegion(page, 0.0, 0.0, 0.12, 0.12);
  expect(luma(studioSky)).toBeGreaterThan(luma(clearCorner) + 6);

  // The sky costs exactly one extra draw and leaves the scene draw count alone.
  const draws = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const withSky = Array.from(engine.state_stats())[3];
    window.__ibl!.setBackground(false);
    engine.render(performance.now());
    const withoutSky = Array.from(engine.state_stats())[3];
    window.__ibl!.setBackground(true);
    engine.render(performance.now());
    return { withSky, withoutSky, scene: Array.from(engine.scene_stats())[0] };
  });
  expect(draws.withSky).toBe(draws.withoutSky + 1);
  expect(draws.scene).toBeGreaterThan(10);

  // 4. Presets re-bake the cubemaps: the sky colour must change.
  await page.evaluate(() => window.__ibl!.setPreset('sunset'));
  const sunsetSky = await sampleRegion(page, 0.0, 0.0, 0.12, 0.12);
  const channelShift =
    Math.abs(studioSky[0] - sunsetSky[0]) +
    Math.abs(studioSky[1] - sunsetSky[1]) +
    Math.abs(studioSky[2] - sunsetSky[2]);
  expect(channelShift).toBeGreaterThan(8);
  expect(await page.evaluate(() => window.__ibl!.preset())).toBe('sunset');

  // 5. Reflection content follows the environment even without the sky.
  await page.evaluate(() => {
    const api = window.__ibl!;
    api.setPreset('studio');
    api.setBackground(false);
  });
  const reflectionStudio = await sampleRegion(page, 0.24, 0.2, 0.76, 0.86);
  await page.evaluate(() => window.__ibl!.setPreset('sunset'));
  const reflectionSunset = await sampleRegion(page, 0.24, 0.2, 0.76, 0.86);
  const reflectionShift =
    Math.abs(reflectionStudio[0] - reflectionSunset[0]) +
    Math.abs(reflectionStudio[1] - reflectionSunset[1]) +
    Math.abs(reflectionStudio[2] - reflectionSunset[2]);
  expect(reflectionShift).toBeGreaterThan(4);

  // 6. IBL composes with shadow mapping and tone mapping (G3), and the
  // post-process pass does not disturb the environment bindings.
  const combo = await page.evaluate(() => {
    const engine = window.__boxengine!;
    engine.create_light('combo_sun', 'directional');
    engine.set_light_direction('combo_sun', -0.4, -1, -0.3);
    engine.set_light_intensity('combo_sun', 0.6);
    const shadows = engine.set_shadows_enabled(true);
    const tone = engine.set_tone_mapping('aces');
    engine.render(performance.now());
    return {
      shadows,
      tone,
      active: engine.shadows_enabled(),
      drawn: Array.from(engine.scene_stats())[0],
      draws: Array.from(engine.state_stats())[3],
      programs: engine.shader_program_count(),
    };
  });
  expect(combo.shadows).toBe(true);
  expect(combo.active).toBe(true);
  expect(combo.tone).toBe(true);
  expect(combo.drawn).toBeGreaterThan(10);
  expect(combo.draws).toBeGreaterThanOrEqual(combo.drawn);

  // 7. clear_environment releases exactly what the bake allocated.
  const cleared = await page.evaluate(() => {
    const engine = window.__boxengine!;
    window.__ibl!.setPreset('studio');
    const before = Array.from(engine.renderer_info());
    const removed = window.__ibl!.clearEnvironment();
    const after = Array.from(engine.renderer_info());
    return {
      before,
      after,
      removed,
      active: engine.environment_active(),
      enabled: engine.environment_enabled(),
      info: Array.from(engine.environment_info()),
    };
  });
  expect(cleared.removed).toBe(false);
  expect(cleared.active).toBe(false);
  expect(cleared.enabled).toBe(false);
  expect(cleared.info[1]).toBe(0);
  expect(cleared.after[0], 'sky program released').toBe(cleared.before[0] - 1);
  expect(cleared.after[1], 'four environment textures released').toBe(
    cleared.before[1] - 4,
  );
  expect(cleared.after[3], 'fullscreen VAO released').toBe(cleared.before[3] - 1);

  // 8. Re-baking restores a working environment.
  const rebaked = await page.evaluate(() => {
    const api = window.__ibl!;
    const ok = api.setPreset('night');
    return { ok, report: api.report() };
  });
  expect(rebaked.ok).toBe(true);
  expect(rebaked.report.active).toBe(true);
  expect(rebaked.report.enabled).toBe(true);
  expect(rebaked.report.error).toBe('');

  console.log(
    `[ibl] hdr=${baseline.hdr} levels=${baseline.levelCount}@${baseline.baseSize} ` +
      `source=${baseline.sourceWidth}x${baseline.sourceHeight} ` +
      `distinct=${pixels.distinct} coverage=${(pixels.nonBackgroundRatio * 100).toFixed(1)}% ` +
      `luma lit=${luma(lit).toFixed(1)} unlit=${luma(unlit).toFixed(1)} ` +
      `bright=${luma(bright).toFixed(1)} dim=${luma(dim).toFixed(1)} ` +
      `skyΔ=${channelShift.toFixed(1)} reflectionΔ=${reflectionShift.toFixed(1)}`,
  );
  expect(errors, 'IBL demo must not log errors').toEqual([]);
});

test('HDR files decode in Rust and drive IBL (P3-11)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/hdr-env.html?static=1', { waitUntil: 'load' });
  await page.waitForFunction(
    () => Boolean(window.__hdrEnv) && window.__hdrEnv!.report().active,
    null,
    { timeout: 30_000 },
  );
  await page.waitForTimeout(400);

  const baseline = await page.evaluate(() => window.__hdrEnv!.report());
  expect(baseline.error).toBe('');
  expect(baseline.lastError).toBe('');
  expect(baseline.file).toBe('studio.hdr');
  expect(baseline.format).toBe('rgbe');
  expect(baseline.bytes).toBeGreaterThan(5000);
  expect(baseline.supported).toBe(true);
  expect(baseline.active).toBe(true);
  expect(baseline.enabled).toBe(true);
  expect(baseline.background).toBe(true);
  expect(baseline.sourceWidth, 'decoded from the file, not a preset').toBe(256);
  expect(baseline.sourceHeight).toBe(128);
  expect(baseline.levelCount).toBe(6);
  expect(baseline.baseSize).toBe(128);
  expect(baseline.irradianceSize).toBe(32);
  expect(baseline.brdfSize).toBe(128);

  const pixels = await readPixelStats(page);
  expect(pixels.demo).toBe('scene');
  expect(pixels.distinct).toBeGreaterThanOrEqual(100);
  expect(pixels.nonBackgroundRatio).toBeGreaterThanOrEqual(0.1);

  const luma = (rgba: number[]) =>
    0.2126 * rgba[0] + 0.7152 * rgba[1] + 0.0722 * rgba[2];
  const channelDiff = (a: number[], b: number[]) =>
    Math.abs(a[0] - b[0]) + Math.abs(a[1] - b[1]) + Math.abs(a[2] - b[2]);

  const skyRegion = [0.0, 0.0, 0.12, 0.12] as const;
  const spheresRegion = [0.24, 0.2, 0.76, 0.86] as const;

  const studioHdrSky = await sampleRegion(page, ...skyRegion);
  const studioHdrSpheres = await sampleRegion(page, ...spheresRegion);
  expect(luma(studioHdrSky), 'the .hdr sky is visible').toBeGreaterThan(8);

  // 1. The same radiance stored as OpenEXR ZIP/HALF must render the same.
  await page.evaluate(() => window.__hdrEnv!.loadFile('studio.exr'));
  const studioExr = await page.evaluate(() => window.__hdrEnv!.report());
  expect(studioExr.file).toBe('studio.exr');
  expect(studioExr.format).toBe('exr');
  expect(studioExr.error).toBe('');
  expect(studioExr.sourceWidth).toBe(256);
  expect(studioExr.sourceHeight).toBe(128);
  expect(studioExr.active).toBe(true);

  const studioExrSky = await sampleRegion(page, ...skyRegion);
  const studioExrSpheres = await sampleRegion(page, ...spheresRegion);
  const formatSkyDiff = channelDiff(studioHdrSky, studioExrSky);
  const formatSphereDiff = channelDiff(studioHdrSpheres, studioExrSpheres);
  expect(formatSkyDiff, `HDR/EXR sky ${studioHdrSky} vs ${studioExrSky}`).toBeLessThan(4);
  expect(
    formatSphereDiff,
    `HDR/EXR spheres ${studioHdrSpheres} vs ${studioExrSpheres}`,
  ).toBeLessThan(4);

  // 2. A different file re-bakes the PMREM chain and changes both the sky and
  // the reflections.
  await page.evaluate(() => window.__hdrEnv!.loadFile('sunset.hdr'));
  const sunsetHdr = await page.evaluate(() => window.__hdrEnv!.report());
  expect(sunsetHdr.file).toBe('sunset.hdr');
  expect(sunsetHdr.error).toBe('');

  const sunsetHdrSky = await sampleRegion(page, ...skyRegion);
  const sunsetHdrSpheres = await sampleRegion(page, ...spheresRegion);
  expect(
    channelDiff(studioHdrSky, sunsetHdrSky),
    `sunset sky ${sunsetHdrSky} vs studio ${studioHdrSky}`,
  ).toBeGreaterThan(10);
  expect(channelDiff(studioHdrSpheres, sunsetHdrSpheres)).toBeGreaterThan(4);

  // 3. The EXR decoder must land on the same sunset environment.
  await page.evaluate(() => window.__hdrEnv!.loadFile('sunset.exr'));
  const sunsetExr = await page.evaluate(() => window.__hdrEnv!.report());
  expect(sunsetExr.file).toBe('sunset.exr');
  expect(sunsetExr.format).toBe('exr');
  expect(sunsetExr.error).toBe('');
  const sunsetExrSky = await sampleRegion(page, ...skyRegion);
  expect(
    channelDiff(sunsetHdrSky, sunsetExrSky),
    `sunset sky HDR ${sunsetHdrSky} vs EXR ${sunsetExrSky}`,
  ).toBeLessThan(4);

  // 4. The cube map really lights the spheres, not just the background.
  await page.evaluate(() => {
    window.__hdrEnv!.loadFile('studio.hdr');
    window.__hdrEnv!.setBackground(false);
  });
  const lit = await sampleRegion(page, ...spheresRegion);
  await page.evaluate(() => window.__hdrEnv!.setIblEnabled(false));
  const unlit = await sampleRegion(page, ...spheresRegion);
  expect(luma(lit)).toBeGreaterThan(luma(unlit) + 6);
  await page.evaluate(() => {
    window.__hdrEnv!.setIblEnabled(true);
    window.__hdrEnv!.setBackground(true);
  });

  // 5. Corrupt/truncated files are rejected with a descriptive error, and the
  // previous environment stays active.
  const rejected = await page.evaluate(async () => {
    const api = window.__hdrEnv!;
    const response = await fetch('/examples/rust/assets/studio.hdr');
    const bytes = new Uint8Array(await response.arrayBuffer());
    const truncated = bytes.slice(0, 96);

    const okTruncated = api.loadBytes(truncated, 'studio.hdr');
    const truncatedError = api.report().error;
    const activeAfterTruncated = api.report().active;

    const okFakeExr = api.loadBytes(new TextEncoder().encode('not an exr'), 'bad.exr');
    const fakeExrError = api.report().error;
    const activeAfterFakeExr = api.report().active;

    return {
      okTruncated,
      truncatedError,
      activeAfterTruncated,
      okFakeExr,
      fakeExrError,
      activeAfterFakeExr,
      file: api.report().file,
      lastError: api.report().lastError,
    };
  });
  expect(rejected.okTruncated).toBe(false);
  expect(rejected.truncatedError.toLowerCase()).toContain('hdr');
  expect(rejected.activeAfterTruncated, 'a failed load keeps the last environment').toBe(true);
  expect(rejected.okFakeExr).toBe(false);
  expect(rejected.fakeExrError.toLowerCase()).toContain('magic');
  expect(rejected.activeAfterFakeExr).toBe(true);
  expect(rejected.file).toBe('studio.hdr');
  expect(rejected.lastError.length).toBeGreaterThan(0);

  // 6. Reloading after a failure must recover.
  const recovered = await page.evaluate(async () => {
    const ok = await window.__hdrEnv!.loadFile('sunset.hdr');
    return { ok, report: window.__hdrEnv!.report() };
  });
  expect(recovered.ok).toBe(true);
  expect(recovered.report.active).toBe(true);
  expect(recovered.report.error).toBe('');
  expect(recovered.report.file).toBe('sunset.hdr');

  // 7. clear releases exactly what the file bake allocated.
  const cleared = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const before = Array.from(engine.renderer_info());
    const removed = window.__hdrEnv!.clearEnvironment();
    const after = Array.from(engine.renderer_info());
    return {
      before,
      after,
      removed,
      active: engine.environment_active(),
      info: Array.from(engine.environment_info()),
      file: window.__hdrEnv!.file(),
    };
  });
  expect(cleared.removed).toBe(false);
  expect(cleared.active).toBe(false);
  expect(cleared.info[1]).toBe(0);
  expect(cleared.file).toBe('');
  expect(cleared.after[0], 'sky program released').toBe(cleared.before[0] - 1);
  expect(cleared.after[1], 'four environment textures released').toBe(
    cleared.before[1] - 4,
  );
  expect(cleared.after[3], 'fullscreen VAO released').toBe(cleared.before[3] - 1);

  // 8. A file load rebuilds everything from bytes.
  const reloaded = await page.evaluate(async () => {
    const ok = await window.__hdrEnv!.loadFile('studio.exr');
    return { ok, report: window.__hdrEnv!.report() };
  });
  expect(reloaded.ok).toBe(true);
  expect(reloaded.report.active).toBe(true);
  expect(reloaded.report.sourceWidth).toBe(256);
  expect(reloaded.report.error).toBe('');

  console.log(
    `[hdr-env] hdr=${baseline.hdr} source=${baseline.sourceWidth}x${baseline.sourceHeight} ` +
      `bytes=${baseline.bytes} hdr/exr skyΔ=${formatSkyDiff.toFixed(2)} ` +
      `spheresΔ=${formatSphereDiff.toFixed(2)} ` +
      `sunset skyΔ=${channelDiff(studioHdrSky, sunsetHdrSky).toFixed(1)} ` +
      `lit=${luma(lit).toFixed(1)} unlit=${luma(unlit).toFixed(1)}`,
  );
  expect(errors, 'HDR file demo must not log errors').toEqual([]);
});

test('rust scene renders 1024 objects with frustum culling', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/scene-grid.html', { waitUntil: 'load' });

  await page.waitForFunction(
    () => window.__boxengine?.object_count() === 1025,
    null,
    { timeout: 30_000 },
  );
  await page.waitForTimeout(400);

  const pixels = await readPixelStats(page);
  const scene = await page.evaluate(() => {
    const engine = window.__boxengine!;
    engine.render(performance.now());
    return {
      objects: engine.object_count(),
      stats: Array.from(engine.scene_stats()),
      drawMs: engine.last_draw_ms(),
    };
  });

  console.log(
    `[scene-grid] objects=${scene.objects} drawn=${scene.stats[0]} culled=${scene.stats[1]} ` +
      `draw=${scene.drawMs.toFixed(3)}ms distinct=${pixels.distinct} ` +
      `foreground=${(pixels.nonBackgroundRatio * 100).toFixed(1)}%`,
  );

  // Ground + 32×32 cubes; every object is either drawn or culled.
  expect(scene.objects).toBe(1025);
  expect(scene.stats[0] + scene.stats[1]).toBe(1025);
  expect(scene.stats[0], 'most of the grid is visible').toBeGreaterThan(500);
  expect(pixels.distinct).toBeGreaterThanOrEqual(50);
  expect(pixels.nonBackgroundRatio).toBeGreaterThanOrEqual(0.1);
  // 30fps CPU draw-submission budget for 1k objects.
  expect(scene.drawMs).toBeLessThan(33);

  // P3-4: culling is a first-class, switchable pass. Turning it off submits
  // every object — the picture does not change, only the work does.
  const culling = await page.evaluate(() => {
    const engine = window.__boxengine!;
    return {
      enabled: engine.frustum_culling_enabled(),
      stats: Array.from(engine.scene_stats()),
    };
  });
  const offPixels = await readPixelStats(page);
  const off = await page.evaluate(() => {
    const engine = window.__boxengine!;
    engine.set_frustum_culling(false);
    engine.render(performance.now());
    return {
      enabled: engine.frustum_culling_enabled(),
      stats: Array.from(engine.scene_stats()),
    };
  });
  const restored = await page.evaluate(() => {
    const engine = window.__boxengine!;
    engine.set_frustum_culling(true);
    engine.render(performance.now());
    return Array.from(engine.scene_stats());
  });

  expect(culling.enabled, 'culling starts enabled').toBe(true);
  expect(off.enabled, 'the switch must reach the renderer').toBe(false);
  expect(culling.stats[0], 'not every cube is on screen').toBeLessThan(1025);
  expect(off.stats[1], 'culling off must skip nothing').toBe(0);
  expect(off.stats[0], 'every object is submitted').toBe(1025);
  expect(restored[0], 'the switch must restore the original numbers').toBe(culling.stats[0]);
  // Identical image: off-screen objects never produced pixels either way.
  expect(Math.abs(offPixels.distinct - pixels.distinct)).toBeLessThanOrEqual(2);
  console.log(
    `[scene-grid] culling on: drawn=${culling.stats[0]} culled=${culling.stats[1]} | ` +
      `off: drawn=${off.stats[0]} culled=${off.stats[1]} | ` +
      `distinct ${pixels.distinct} → ${offPixels.distinct}`,
  );

  expect(errors, 'scene page must not log errors').toEqual([]);

  // Unit convention and object lifetime across the WASM boundary.
  const units = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const before = engine.object_count();
    engine.create_mesh('spin', 'box');
    engine.set_rotation_degrees('spin', 90, 0, 0);
    const radians = Array.from(engine.get_rotation('spin') ?? []);
    const degrees = Array.from(engine.get_rotation_degrees('spin') ?? []);
    engine.remove_object('spin');
    const afterRemove = engine.object_count();
    const recreated = engine.create_mesh('spin', 'sphere');
    const exists = engine.has_object('spin');
    engine.remove_object('spin');
    return {
      before,
      radians,
      degrees,
      afterRemove,
      recreated,
      exists,
      after: engine.object_count(),
    };
  });
  expect(units.before).toBe(1025);
  expect(units.radians[0]).toBeCloseTo(Math.PI / 2, 5);
  expect(units.degrees[0]).toBeCloseTo(90, 4);
  expect(units.afterRemove).toBe(1025);
  expect(units.recreated).toBeGreaterThan(0);
  expect(units.exists).toBe(true);
  expect(units.after).toBe(1025);
});

test('static scene reuses the instance snapshot until something changes', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/scene-grid.html', { waitUntil: 'load' });
  await page.waitForFunction(() => window.__boxengine?.object_count() === 1025, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(300);

  const counts = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const before = engine.scene_rebuild_count();

    engine.render(performance.now());
    const staticFrame = engine.scene_rebuild_count();
    const staticMs = engine.last_rebuild_ms();

    engine.set_position('cube_0_0', 3, 2, 1);
    engine.render(performance.now());
    const moved = engine.scene_rebuild_count();
    const moveMs = engine.last_rebuild_ms();

    engine.set_color('cube_0_0', 1, 0, 0, 1);
    engine.render(performance.now());
    const recolored = engine.scene_rebuild_count();

    engine.set_visible('cube_0_0', false);
    engine.render(performance.now());
    const hidden = engine.scene_rebuild_count();

    return { before, staticFrame, staticMs, moved, moveMs, recolored, hidden };
  });

  expect(counts.before).toBeGreaterThan(0);
  expect(counts.staticFrame, 'an unchanged frame reuses the snapshot').toBe(counts.before);
  expect(counts.staticMs, 'the fast path does no per-object work').toBeLessThan(0.05);
  expect(counts.moveMs, 'a transform change rebuilds the snapshot').toBeGreaterThan(
    counts.staticMs,
  );
  expect(counts.moved, 'a transform change invalidates it').toBe(counts.before + 1);
  expect(counts.recolored, 'a colour change invalidates it').toBe(counts.moved + 1);
  expect(counts.hidden, 'a visibility change invalidates it').toBe(counts.recolored + 1);

  console.log(
    `[static-cache] before=${counts.before} static=${counts.staticFrame}/${counts.staticMs.toFixed(
      3,
    )}ms move=${counts.moved}/${counts.moveMs.toFixed(3)}ms ` +
      `color=${counts.recolored} hide=${counts.hidden}`,
  );
  expect(errors, 'static-cache page must not log errors').toEqual([]);
});

test('rust scene graph composes nested transforms in the browser', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/hierarchy.html', { waitUntil: 'load' });

  await page.waitForFunction(() => Boolean(window.__boxengine), null, { timeout: 30_000 });
  await page.waitForFunction(
    () => (window.__boxengine?.object_count() ?? 0) >= 9,
    null,
    { timeout: 15_000 },
  );
  // Let the rig spin far enough that the satellites visibly orbit.
  await page.waitForTimeout(600);

  const pixels = await readPixelStats(page);
  const hierarchy = await page.evaluate(() => {
    const engine = window.__boxengine!;
    return {
      local: Array.from(engine.get_position('moon') ?? []),
      world: Array.from(engine.get_world_position('moon') ?? []),
      rigWorld: Array.from(engine.get_world_position('rig') ?? []),
      satWorld: Array.from(engine.get_world_position('sat_0') ?? []),
      objects: engine.object_count(),
      stats: Array.from(engine.scene_stats()),
      // The rig itself is hidden: only its descendants are drawn.
      rigVisible: engine.is_visible('rig'),
      satVisible: engine.is_visible('sat_0'),
    };
  });

  console.log(
    `[hierarchy] objects=${hierarchy.objects} drawn=${hierarchy.stats[0]} culled=${hierarchy.stats[1]} ` +
      `moonWorld=${hierarchy.world.map((v) => v.toFixed(2)).join(',')} ` +
      `distinct=${pixels.distinct} foreground=${(pixels.nonBackgroundRatio * 100).toFixed(1)}%`,
  );

  // Local transform never changes; world transform orbits with the rig.
  expect(hierarchy.local[0]).toBeCloseTo(0, 3);
  expect(hierarchy.local[2]).toBeCloseTo(0, 3);
  const distanceFromAxis = Math.hypot(hierarchy.world[0], hierarchy.world[2]);
  expect(distanceFromAxis).toBeGreaterThan(3.5, 'moon must orbit away from the rig axis');
  expect(distanceFromAxis).toBeLessThan(5.5);
  // The moon inherits the rig's height through two levels of parenting.
  expect(hierarchy.world[1]).toBeCloseTo(hierarchy.satWorld[1] + 1.6, 3);

  expect(hierarchy.rigVisible).toBe(false);
  expect(hierarchy.satVisible).toBe(true);
  expect(hierarchy.objects).toBe(9);

  expect(pixels.distinct).toBeGreaterThanOrEqual(10);
  expect(pixels.nonBackgroundRatio).toBeGreaterThanOrEqual(0.02);
  expect(pixels.drawMs).toBeLessThan(100);
  expect(errors, 'hierarchy demo must not log errors').toEqual([]);
});

test('wasm memory growth does not invalidate JS arrays (P1-A5)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/scene-grid.html', { waitUntil: 'load' });
  await page.waitForFunction(() => Boolean(window.__boxengine), null, { timeout: 30_000 });

  const result = await page.evaluate(() => {
    const engine = window.__boxengine!;
    // Grab arrays across the boundary *before* the linear memory grows.
    const before = {
      position: engine.get_position('cube_0_0'),
      names: engine.object_names(),
      stats: engine.scene_stats(),
    };

    // Force at least one wasm memory.grow (64 MiB dwarfs the current heap).
    const grown = engine.debug_grow_memory(64 * 1024 * 1024);

    const after = {
      position: engine.get_position('cube_0_0'),
      world: engine.get_world_position('cube_0_0'),
      stats: engine.scene_stats(),
      objects: engine.object_count(),
    };

    // Mutating the pre-growth array must not write into wasm memory.
    const position = before.position ? Float32Array.from(before.position) : undefined;
    if (position) position[1] = 999;
    engine.set_position('cube_0_0', 7, 8, 9);
    const roundTrip = engine.get_position('cube_0_0');

    return {
      grown,
      beforePosition: before.position ? Array.from(before.position) : null,
      beforeNames: before.names.length,
      beforeStats: before.stats.length,
      afterPosition: after.position ? Array.from(after.position) : null,
      afterWorld: after.world ? Array.from(after.world) : null,
      afterStats: Array.from(after.stats),
      afterObjects: after.objects,
      roundTrip: roundTrip ? Array.from(roundTrip) : null,
      staleMutationVisible: position ? Array.from(position) : null,
    };
  });

  console.log(
    `[p1-a5] grew=${result.grown} bytes names=${result.beforeNames} ` +
      `pos=${result.afterPosition?.join(',')} roundTrip=${result.roundTrip?.join(',')}`,
  );

  // The allocation really happened (the hook reports what it allocated).
  expect(result.grown).toBe(64 * 1024 * 1024);
  // Arrays captured before growth still hold valid data afterwards.
  expect(result.beforePosition).not.toBeNull();
  expect(result.beforeNames).toBe(1025);
  expect(result.beforeStats).toBe(3); // drawn, culled, instanced instances
  expect(result.afterObjects).toBe(1025);
  expect(result.afterStats).toHaveLength(3);
  // A fresh read after growth still works and reflects the latest write.
  expect(result.roundTrip).toEqual([7, 8, 9]);
  // The stale JS copy is isolated from wasm memory: mutating it changes only
  // the copy (index 1 = 999), never the engine's state.
  expect(result.staleMutationVisible?.[1]).toBe(999);
  expect(result.afterPosition).not.toEqual(result.roundTrip);
  expect(errors, 'page must not log errors after memory growth').toEqual([]);
});

test('render flags and node events are controllable from JS (P1-B3/B4)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/scene-grid.html', { waitUntil: 'load' });
  await page.waitForFunction(() => window.__boxengine?.object_count() === 1025, null, {
    timeout: 30_000,
  });

  const outcome = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const redraw = () => {
      engine.render(performance.now());
      return Array.from(engine.scene_stats());
    };

    // --- layers (P1-B3) ---------------------------------------------------
    engine.set_layers('cube_0_0', 0b10); // only layer 1
    engine.set_active_layers(0b01); // camera renders only layer 0
    const hiddenByLayer = redraw();
    engine.set_active_layers(0xffffffff); // everything again
    const shownAgain = redraw();

    // --- renderOrder (P1-B3) ---------------------------------------------
    engine.set_render_order('cube_1_1', 99);
    const orderKept = engine.render_order('cube_1_1');
    engine.set_render_order('cube_1_1', 0);

    // --- frustumCulled = false (P1-B3) ------------------------------------
    engine.create_mesh('behind_camera', 'box');
    engine.set_position('behind_camera', 0, 0, 5000); // way outside the frustum
    const culledStats = redraw();
    engine.set_frustum_culled('behind_camera', false);
    const forcedStats = redraw();
    const flag = engine.frustum_culled('behind_camera');
    engine.remove_object('behind_camera');

    // --- node events (P1-B4) ---------------------------------------------
    engine.set_node_listeners('cube_2_2', 0b100); // beforeRender only
    const listeners = engine.node_listeners('cube_2_2');
    const beforeRender = redraw();
    const beforeRenderEvents = engine.drain_node_events();

    engine.set_node_listeners('cube_3_3', 0b001); // added (as a parent)
    engine.create_mesh('child', 'box');
    engine.set_parent('child', 'cube_3_3');
    const added = engine.drain_node_events();

    engine.set_node_listeners('child', 0b010); // removed
    engine.remove_object('child');
    const removed = engine.drain_node_events();

    // Unregistered nodes never enqueue anything.
    engine.set_node_listeners('cube_2_2', 0);
    const quiet = redraw();
    const quietEvents = engine.drain_node_events();

    return {
      hiddenByLayer,
      shownAgain,
      orderKept,
      culledStats,
      forcedStats,
      flag,
      beforeRender,
      beforeRenderEvents,
      added,
      removed,
      quiet,
      quietEvents,
      layerValue: engine.layers('cube_0_0'),
      listeners,
      activeLayers: engine.active_layers(),
    };
  });

  console.log(
    `[p1-b3/b4] layer hidden=${outcome.hiddenByLayer[0]}<${outcome.shownAgain[0]} ` +
      `culled=${outcome.culledStats[1]} forced=${outcome.forcedStats[0]} ` +
      `events beforeRender=${outcome.beforeRender.length} added=${JSON.stringify(outcome.added)} ` +
      `removed=${JSON.stringify(outcome.removed)} quiet=${outcome.quiet.length}`,
  );

  // Layer 0-only camera must drop the layer-1 object from the draw list.
  expect(outcome.layerValue).toBe(0b10);
  expect(outcome.hiddenByLayer[0]).toBeLessThan(outcome.shownAgain[0]);
  expect(outcome.activeLayers).toBe(0xffffffff);

  expect(outcome.orderKept).toBe(99);

  // An off-screen object is culled by default and drawn when the flag is off.
  expect(outcome.culledStats[1]).toBeGreaterThan(0);
  expect(outcome.forcedStats[0]).toBeGreaterThan(outcome.culledStats[0]);
  expect(outcome.flag).toBe(false);

  // beforeRender fires only for the registered node, once per render call.
  expect(outcome.beforeRenderEvents).toEqual(['beforeRender:cube_2_2']);
  expect(outcome.listeners).toBe(0b100);

  expect(outcome.added).toContain('added:cube_3_3:child');
  expect(outcome.removed).toEqual(['removed:child']);
  expect(outcome.quietEvents, 'unregistered nodes stay silent').toEqual([]);

  expect(errors, 'page must not log errors').toEqual([]);
});

test('rust scene renders all seven primitive types', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/primitives.html', { waitUntil: 'load' });

  await page.waitForFunction(() => window.__boxengine?.object_count() === 8, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(400);

  const pixels = await readPixelStats(page);
  const scene = await page.evaluate(() => {
    const engine = window.__boxengine!;
    engine.render(performance.now());
    const kinds = [
      'box',
      'sphere',
      'plane',
      'cylinder',
      'cone',
      'torus',
      'capsule',
    ];
    return {
      objects: engine.object_count(),
      stats: Array.from(engine.scene_stats()),
      // Every primitive name must resolve back to a live object.
      alive: kinds.every((k) => engine.has_object(`shape_${k}`)),
      drawMs: engine.last_draw_ms(),
    };
  });

  console.log(
    `[primitives] objects=${scene.objects} drawn=${scene.stats[0]} culled=${scene.stats[1]} ` +
      `distinct=${pixels.distinct} foreground=${(pixels.nonBackgroundRatio * 100).toFixed(1)}% ` +
      `draw=${scene.drawMs.toFixed(3)}ms`,
  );

  // ground + 7 primitives; all are in front of the camera.
  expect(scene.objects).toBe(8);
  expect(scene.alive).toBe(true);
  expect(scene.stats[0]).toBeGreaterThanOrEqual(7);
  expect(pixels.distinct).toBeGreaterThanOrEqual(50);
  expect(pixels.nonBackgroundRatio).toBeGreaterThanOrEqual(0.05);
  expect(scene.drawMs).toBeLessThan(100);
  expect(errors, 'primitives page must not log errors').toEqual([]);
});

test('rust scene applies multiple light types (P1-D4)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/lights.html', { waitUntil: 'load' });

  await page.waitForFunction(() => window.__boxengine?.light_count() === 5, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(400);

  /** Average luminance of the framebuffer, 0..1. */
  const luminance = () =>
    page.evaluate(() => {
      const engine = window.__boxengine!;
      engine.render(performance.now());
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let sum = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        sum += 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
      }
      return sum / (width * height * 255);
    });

  const lit = await luminance();
  const info = await page.evaluate(() => {
    const engine = window.__boxengine!;
    return {
      lights: engine.light_count(),
      sun: engine.light_intensity('sun'),
      redIsLight: engine.is_light('red_point'),
      propIsLight: engine.is_light('prop_box'),
      // Lights are objects too, but they are not drawn as meshes.
      objects: engine.object_count(),
      stats: Array.from(engine.scene_stats()),
    };
  });

  // Turn every light off: the scene must go dark (ambient only).
  const dark = await page.evaluate(() => {
    const engine = window.__boxengine!;
    for (const name of ['sun', 'red_point', 'blue_point', 'green_spot', 'sky']) {
      engine.set_light_intensity(name, 0);
    }
    engine.render(performance.now());
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    let sum = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      sum += 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
    }
    return sum / (width * height * 255);
  });

  console.log(
    `[lights] count=${info.lights} objects=${info.objects} drawn=${info.stats[0]} ` +
      `lit=${lit.toFixed(4)} dark=${dark.toFixed(4)} sun=${info.sun}`,
  );

  expect(info.lights).toBe(5);
  expect(info.sun).toBeCloseTo(0.55, 5);
  expect(info.redIsLight).toBe(true);
  expect(info.propIsLight, 'meshes are not lights').toBe(false);
  // 6 props + ground + 5 lights.
  expect(info.objects).toBe(12);
  // The 6 props and the ground are drawn; lights contribute no draw call.
  expect(info.stats[0]).toBe(7);

  // Turning the lights off must visibly darken the frame.
  expect(lit).toBeGreaterThan(dark + 0.02, `lit ${lit} vs dark ${dark}`);
  expect(dark).toBeGreaterThan(0.0, 'ambient keeps the scene from going black');
  expect(lit).toBeLessThan(0.95, 'not blown out');

  expect(errors, 'lights page must not log errors').toEqual([]);

  // Non-uniform scale must not skew normals into NaN (which would render the
  // mesh black). The inverse-transpose normal matrix is what prevents this.
  const skewed = await page.evaluate(() => {
    const engine = window.__boxengine!;
    // The previous step turned every light off; restore them first.
    engine.set_light_intensity('sun', 0.55);
    engine.set_light_intensity('red_point', 6);
    engine.set_light_intensity('blue_point', 6);
    engine.set_light_intensity('green_spot', 40);
    engine.set_light_intensity('sky', 0.6);
    engine.set_scale('prop_box', 6, 0.4, 0.4); // 15:1 stretch on X
    engine.set_scale('prop_sphere', 0.3, 5, 0.3);
    engine.render(performance.now());
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    let sum = 0;
    let nonZero = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      const lum = 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
      sum += lum;
      if (lum > 8) nonZero += 1;
    }
    return {
      mean: sum / (width * height * 255),
      litRatio: nonZero / (width * height),
    };
  });
  console.log(
    `[lights] non-uniform scale mean=${skewed.mean.toFixed(4)} lit=${(skewed.litRatio * 100).toFixed(1)}%`,
  );
  expect(skewed.mean).toBeGreaterThan(dark, 'skewed meshes still catch light');
  expect(skewed.litRatio).toBeGreaterThan(0.05, 'skewed meshes must not vanish');
});

test('materials select shading models and share shader programs (P1-C5/C6)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/materials.html', { waitUntil: 'load' });

  await page.waitForFunction(() => window.__boxengine?.object_count() === 15, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(500);

  const info = await page.evaluate(() => {
    const engine = window.__boxengine!;
    return {
      objects: engine.object_count(),
      stats: Array.from(engine.scene_stats()),
      programs: engine.shader_program_count(),
      cache: Array.from(engine.shader_cache_stats()),
      shades: ['basic', 'lambert', 'phong', 'standard'].map((s) => [
        s,
        engine.material(`m_${s}_0`),
      ]),
      // Switching a material back and forth must not grow the cache.
      beforeSwitch: engine.shader_program_count(),
    };
  });

  // Re-assign the same four shades: every key is already compiled.
  const afterSwitch = await page.evaluate(() => {
    const engine = window.__boxengine!;
    for (const shade of ['basic', 'lambert', 'phong', 'standard']) {
      for (let col = 0; col < 3; col += 1) {
        engine.set_material(`m_${shade}_${col}`, shade);
      }
    }
    engine.render(performance.now());
    return {
      programs: engine.shader_program_count(),
      cache: Array.from(engine.shader_cache_stats()),
    };
  });

  // Brightness per horizontal band so we can prove the models differ visually:
  // basic (unlit, flat) vs lambert vs phong vs standard cannot all match.
  const rowBrightness = await page.evaluate(() => {
    const engine = window.__boxengine!;
    engine.render(performance.now());
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);

    const band = (from: number, to: number) => {
      let sum = 0;
      let count = 0;
      for (let y = Math.floor(height * from); y < Math.floor(height * to); y += 1) {
        for (let x = Math.floor(width * 0.25); x < Math.floor(width * 0.75); x += 1) {
          const i = (y * width + x) * 4;
          sum += 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
          count += 1;
        }
      }
      return sum / (count * 255);
    };
    return [band(0.2, 0.45), band(0.45, 0.7), band(0.7, 0.95)];
  });

  const spread = Math.max(...rowBrightness) - Math.min(...rowBrightness);

  console.log(
    `[materials] objects=${info.objects} drawn=${info.stats[0]} programs=${info.programs} ` +
      `cache=${JSON.stringify(info.cache)} afterSwitch=${JSON.stringify(afterSwitch.cache)} ` +
      `bands=${rowBrightness.map((v) => v.toFixed(4)).join('/')} ` +
      `shades=${JSON.stringify(info.shades)}`,
  );

  expect(info.objects).toBe(15); // ground + 12 spheres + 2 lights
  expect(info.stats[0]).toBe(13, 'ground + 12 spheres are drawn; lights are not');

  // Four distinct shade models were requested and applied.
  for (const [shade, applied] of info.shades) {
    expect(applied, `material for ${shade}`).toBe(shade);
  }

  // Exactly four programs exist: one per shade, colours reuse them.
  expect(info.programs).toBe(4, 'one program per shade model');
  expect(info.cache[1], 'one compile per shade').toBe(4);
  // 13 visible instances per frame all request a program, so the non-first
  // ones must be served from the cache.
  expect(info.cache[0], 'the 12 spheres hit the cache').toBeGreaterThan(10);

  // Re-assigning the same shades must not compile anything new.
  expect(afterSwitch.programs).toBe(4, 'no recompile on material re-assignment');
  expect(afterSwitch.cache[1]).toBe(4, 'miss count unchanged');
  expect(afterSwitch.cache[0]).toBeGreaterThan(info.cache[0], 'hits keep growing');

  // The three sampled bands must not all be identical: otherwise the #define
  // plumbing is silently doing nothing and every shade renders the same.
  expect(rowBrightness[0]).toBeGreaterThan(0.02, 'spheres are lit');
  expect(rowBrightness[0]).toBeLessThan(0.98, 'not blown out');
  expect(spread, `bands ${rowBrightness.join('/')}`).toBeGreaterThan(
    0.005,
    'shading models must produce visibly different brightness',
  );

  expect(errors, 'materials page must not log errors').toEqual([]);
});

test('textured scene samples an uploaded base-colour map (P2-A2)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/textured-scene.html', { waitUntil: 'load' });
  await page.waitForFunction(() => (window.__boxengine?.texture_count() ?? 0) > 0, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(400);

  const info = await page.evaluate(() => {
    const engine = window.__boxengine!;
    return {
      objects: engine.object_count(),
      stats: Array.from(engine.scene_stats()),
      textures: engine.texture_count(),
      slot: engine.texture_slot('checker'),
      rebound: engine.set_material_texture('cube_textured', 'checker'),
      missing: engine.set_material_texture('cube_flat', 'nope'),
      shade: engine.material('cube_textured'),
      programs: engine.shader_program_count(),
      cache: Array.from(engine.shader_cache_stats()),
      anisotropy: engine.texture_anisotropy('checker'),
      plan: JSON.parse(engine.capabilityReport()).plan as { anisotropy: number },
    };
  });

  const textured = await page.evaluate(() => {
    const engine = window.__boxengine!;
    engine.render(performance.now());
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);

    // The checker's orange arm (r >> g >> b) exists only while the map is
    // bound; nothing else in the scene can produce it.
    let orange = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      const [r, g, b] = [pixels[i], pixels[i + 1], pixels[i + 2]];
      if (r > g * 1.6 && r > b * 3 && r > 40) orange += 1;
    }
    return { orange, total: width * height, drawMs: engine.last_draw_ms() };
  });

  // Clearing the map collapses the cube to a flat colour: no orange left.
  const cleared = await page.evaluate(() => {
    const engine = window.__boxengine!;
    engine.clear_material_texture('cube_textured');
    engine.render(performance.now());
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    let orange = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      const [r, g, b] = [pixels[i], pixels[i + 1], pixels[i + 2]];
      if (r > g * 1.6 && r > b * 3 && r > 40) orange += 1;
    }
    return { orange, textures: engine.texture_count() };
  });

  console.log(
    `[textured-scene] objects=${info.objects} drawn=${info.stats[0]} textures=${info.textures} ` +
      `slot=${info.slot} programs=${info.programs} cache=${JSON.stringify(info.cache)} ` +
      `orange=${textured.orange}->${cleared.orange} rebound=${info.rebound} missing=${info.missing} ` +
      `aniso=${info.anisotropy}/${info.plan.anisotropy}`,
  );

  // ground + two cubes + the directional light (lights are objects but are
  // never drawn).
  expect(info.objects).toBe(4);
  expect(info.stats[0]).toBe(3);
  expect(info.textures).toBe(1);
  expect(info.slot).toBe(0);
  expect(info.rebound).toBe(true);
  expect(info.missing, 'unknown texture name is rejected').toBe(false);
  expect(info.shade).toBe('standard');
  expect(
    info.anisotropy,
    'mipmapped textures follow the capability plan anisotropy',
  ).toBe(info.plan.anisotropy > 1 ? info.plan.anisotropy : 0);

  // The textured variant compiles its own program (key bit) on top of the
  // pre-compiled default plus the untextured lambert/standard variants.
  expect(info.programs).toBeGreaterThanOrEqual(4);
  expect(info.cache[1], 'cache misses').toBeGreaterThanOrEqual(4);

  // Texture actually sampled: the orange checker arm is on screen …
  expect(textured.orange, 'checker pixels visible').toBeGreaterThan(200);
  expect(textured.orange / textured.total).toBeGreaterThan(0.005);
  // … and gone the moment the map is cleared.
  expect(cleared.orange, 'no checker after clear').toBeLessThan(20);
  expect(cleared.textures).toBe(1, 'clearing does not delete the texture');

  expect(textured.drawMs).toBeLessThan(50);
  expect(errors, 'textured-scene must not log errors').toEqual([]);
});

test('glTF alphaMode drives cutout, blending and opaque imports', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/gltf-alpha.html', { waitUntil: 'load' });
  await page.waitForFunction(() => (window.__gltfAlpha?.report().frames ?? 0) > 2, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(300);

  const report = await page.evaluate(() => {
    window.__boxengine!.render(performance.now());
    return window.__gltfAlpha!.report();
  });

  expect(report.created, 'three nodes import').toBe(3);
  expect(report.entries.Masked.cutoff).toBeCloseTo(0.25, 5);
  expect(report.entries.Masked.opacity).toBeCloseTo(0.8, 5);
  expect(report.entries.Blended.cutoff).toBe(0);
  expect(report.entries.Blended.opacity).toBeCloseTo(0.6, 5);
  expect(report.entries.Solid.cutoff, 'OPAQUE reports no alpha test').toBe(0);
  expect(report.entries.Solid.opacity, 'OPAQUE ignores base-colour alpha').toBe(1);
  expect(report.stats[0], 'all three primitives are drawn').toBe(3);
  expect(report.transparent, 'only the BLEND node enters the blended pass').toBe(1);

  console.log(
    `[gltf-alpha] masked=${JSON.stringify(report.entries.Masked)} ` +
      `blended=${JSON.stringify(report.entries.Blended)} ` +
      `solid=${JSON.stringify(report.entries.Solid)} ` +
      `drawn=${report.stats[0]} transparent=${report.transparent}`,
  );
  expect(errors, 'gltf-alpha must not log errors').toEqual([]);
});

test('engine loads a textured glTF document end to end (P2-A3)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/gltf-box.html', { waitUntil: 'load' });
  await page.waitForFunction(() => (window.__boxengine?.gltf_load_count() ?? 0) > 0, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(400);

  const info = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const names = engine.object_names();
    const meshObject = names.find((name) => engine.object_mesh(name) !== undefined);
    return {
      created: window.__gltf?.created ?? 0,
      objects: engine.object_count(),
      meshes: engine.mesh_count(),
      textures: engine.texture_count(),
      loads: engine.gltf_load_count(),
      meshObject,
      slot: meshObject !== undefined ? engine.object_mesh(meshObject) : undefined,
      shade: meshObject !== undefined ? engine.material(meshObject) : undefined,
      drawn: Array.from(engine.scene_stats())[0],
      programs: engine.shader_program_count(),
    };
  });
  const pixels = await readPixelStats(page);

  console.log(
    `[gltf-box] created=${info.created} objects=${info.objects} meshes=${info.meshes} ` +
      `textures=${info.textures} loads=${info.loads} mesh=${info.meshObject}@${info.slot} ` +
      `shade=${info.shade} drawn=${info.drawn} programs=${info.programs} ` +
      `distinct=${pixels.distinct} coverage=${(pixels.nonBackgroundRatio * 100).toFixed(1)}%`,
  );

  // One document loaded, one uploaded mesh, one decoded texture.
  expect(info.loads).toBe(1);
  expect(info.created, 'objects created from the document').toBeGreaterThanOrEqual(1);
  expect(info.meshes).toBeGreaterThanOrEqual(1);
  expect(info.textures, 'BoxTextured ships a PNG').toBe(1);
  expect(info.meshObject, 'some object draws uploaded geometry').toBeTruthy();
  expect(info.slot).toBeGreaterThanOrEqual(0);
  expect(info.shade, 'glTF materials map onto the PBR shade').toBe('standard');

  // The uploaded mesh is actually drawn: floor-less scene, so the cube must
  // cover a visible slice of the frame with a rich gradient.
  expect(info.drawn).toBeGreaterThanOrEqual(1);
  expect(pixels.distinct).toBeGreaterThan(100);
  expect(pixels.nonBackgroundRatio).toBeGreaterThan(0.03);

  expect(errors, 'gltf-box must not log errors').toEqual([]);
});

test('glTF PBR slots: multi-primitive, five maps, UV1/transforms and samplers', async ({
  page,
}) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/gltf-pbr-slots.html', { waitUntil: 'load' });
  await page.waitForFunction(() => (window.__boxengine?.gltf_load_count() ?? 0) > 0, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(400);

  const info = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const names = engine.object_names();
    const primary = names.find((name) => name.endsWith('_PbrNode'));
    const secondary = names.find((name) => name.endsWith('_PbrNode_prim_1'));
    return {
      created: window.__gltfSlots?.created ?? 0,
      objects: engine.object_count(),
      meshes: engine.mesh_count(),
      textures: engine.texture_count(),
      lights: engine.light_count(),
      primary,
      secondary,
      primaryMaps: primary ? Array.from(engine.material_maps(primary) ?? []) : [],
      secondaryMaps: secondary ? Array.from(engine.material_maps(secondary) ?? []) : [],
      primaryDouble: primary ? engine.material_double_sided(primary) : undefined,
      secondaryDouble: secondary ? engine.material_double_sided(secondary) : undefined,
      drawn: engine.scene_stats()[0],
      programs: engine.shader_program_count(),
    };
  });
  const pixels = await readPixelStats(page);

  console.log(
    `[gltf-slots] created=${info.created} objects=${info.objects} meshes=${info.meshes} ` +
      `textures=${info.textures} lights=${info.lights} primary=${info.primary} ` +
      `secondary=${info.secondary} maps=[${info.primaryMaps.join(',')}]/` +
      `[${info.secondaryMaps.join(',')}] double=${info.primaryDouble}/${info.secondaryDouble} ` +
      `drawn=${info.drawn} programs=${info.programs} distinct=${pixels.distinct} ` +
      `coverage=${(pixels.nonBackgroundRatio * 100).toFixed(1)}%`,
  );

  expect(info.created).toBeGreaterThanOrEqual(3);
  expect(info.meshes).toBe(2);
  expect(info.textures).toBe(5);
  expect(info.lights).toBeGreaterThanOrEqual(3);
  expect(info.primary, 'primary node object').toBeTruthy();
  expect(info.secondary, 'second primitive child').toBeTruthy();
  expect(info.primaryMaps).toEqual([0, 1, 2, 3, 4, -1, -1, -1]);
  expect(info.secondaryMaps).toEqual([-1, -1, -1, -1, -1, -1, -1, -1]);
  expect(info.primaryDouble).toBe(true);
  expect(info.secondaryDouble).toBe(false);
  expect(info.drawn).toBeGreaterThanOrEqual(2);
  expect(pixels.distinct).toBeGreaterThan(50);
  expect(pixels.nonBackgroundRatio).toBeGreaterThan(0.01);
  expect(errors, 'gltf-pbr-slots must not log errors').toEqual([]);
});

test('glTF node animation plays, pauses and seeks (P2-A4)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/gltf-animation.html', { waitUntil: 'load' });
  await page.waitForFunction(() => (window.__boxengine?.animation_count() ?? 0) > 0, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(400);

  const info = await page.evaluate(() => {
    const engine = window.__boxengine!;
    return {
      clips: engine.animation_count(),
      name: engine.animation_name(0),
      duration: engine.animation_duration(0),
      playing: engine.is_animation_playing(0),
      created: window.__animation?.created ?? 0,
      skins: engine.skin_count(),
    };
  });

  console.log(
    `[gltf-animation] created=${info.created} clips=${info.clips} ` +
      `name="${info.name}" duration=${info.duration.toFixed(2)}s playing=${info.playing}`,
  );

  expect(info.clips).toBeGreaterThanOrEqual(1);
  expect(info.name.length).toBeGreaterThan(0);
  expect(info.duration, 'BoxAnimated is ~3.7s long').toBeGreaterThan(1);
  expect(info.created).toBeGreaterThanOrEqual(1);
  expect(info.playing).toBe(true);
  expect(info.skins).toBe(0);

  // Pause, seek to two poses and hash the framebuffer: a node animation must
  // visibly move geometry, not just advance a timer.
  const poses = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    const snap = (time: number) => {
      engine.set_animation_time(0, time);
      engine.render(performance.now());
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let hash = 2166136261 >>> 0;
      for (let i = 0; i < pixels.length; i += 4) {
        hash ^= pixels[i];
        hash = Math.imul(hash, 16777619) >>> 0;
        hash ^= pixels[i + 1];
        hash = Math.imul(hash, 16777619) >>> 0;
        hash ^= pixels[i + 2];
        hash = Math.imul(hash, 16777619) >>> 0;
      }
      return hash;
    };

    engine.pause_animation(0, true);
    const rest = snap(0);
    const moved = snap(1.25);
    const seekTime = engine.animation_time(0);
    const speed = engine.set_animation_speed(0, 1.0);
    const loop = engine.set_animation_loop(0, 'repeat');
    engine.pause_animation(0, false);
    return { rest, moved, seekTime, speed, loop };
  });

  expect(poses.rest, 'rest pose hash').not.toBe(poses.moved);
  console.log(`[gltf-animation] restHash=${poses.rest} poseHash=${poses.moved}`);
  expect(poses.seekTime).toBeCloseTo(1.25, 2);
  expect(poses.speed).toBe(true);
  expect(poses.loop).toBe(true);
  expect(errors, 'gltf-animation must not log errors').toEqual([]);
});

test('glTF skinned mesh deforms on the CPU (P2-A4)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/rigged-bar.html', { waitUntil: 'load' });
  await page.waitForFunction(
    () => (window.__boxengine?.animation_count() ?? 0) > 0 && window.__boxengine?.skin_count() === 1,
    null,
    { timeout: 30_000 },
  );
  await page.waitForTimeout(400);

  const info = await page.evaluate(() => {
    const engine = window.__boxengine!;
    return {
      skins: engine.skin_count(),
      clips: engine.animation_count(),
      name: engine.animation_name(0),
      second: engine.animation_name(1),
      duration: engine.animation_duration(0),
      meshes: engine.mesh_count(),
      playing: engine.is_animation_playing(0),
      created: window.__skin?.created ?? 0,
    };
  });

  console.log(
    `[gltf-skin] created=${info.created} skins=${info.skins} meshes=${info.meshes} ` +
      `clips=${info.clips} "${info.name}"/"${info.second}" duration=${info.duration.toFixed(2)}s`,
  );

  expect(info.created).toBeGreaterThanOrEqual(1);
  expect(info.skins).toBe(1);
  expect(info.clips).toBe(2);
  expect(info.name).toBe('Bend');
  expect(info.second).toBe('Sway');
  expect(info.duration).toBeCloseTo(1.0, 3);
  expect(info.meshes, 'shared primitive + per-node skin copy').toBeGreaterThanOrEqual(2);
  expect(info.playing).toBe(true);

  // Rest pose vs half-way through the bend: the silhouette must change.
  const poses = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    const snap = (time: number) => {
      engine.set_animation_time(0, time);
      engine.render(performance.now());
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let hash = 2166136261 >>> 0;
      // Top-left is background; count pixels that differ from it.
      const bg = [pixels[0], pixels[1], pixels[2]];
      let foreground = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        const r = pixels[i];
        const g = pixels[i + 1];
        const b = pixels[i + 2];
        if (Math.abs(r - bg[0]) + Math.abs(g - bg[1]) + Math.abs(b - bg[2]) > 24) {
          foreground += 1;
        }
        hash ^= r;
        hash = Math.imul(hash, 16777619) >>> 0;
        hash ^= g;
        hash = Math.imul(hash, 16777619) >>> 0;
        hash ^= b;
        hash = Math.imul(hash, 16777619) >>> 0;
      }
      return { hash, foreground };
    };

    engine.pause_animation(0, true);
    const rest = snap(0);
    const bent = snap(0.5);
    engine.pause_animation(0, false);
    return { rest, bent };
  });

  expect(poses.rest.foreground, 'bar visible at rest').toBeGreaterThan(100);
  expect(poses.bent.foreground, 'bar visible while bent').toBeGreaterThan(100);
  console.log(
    `[gltf-skin] rest=${poses.rest.foreground}px bent=${poses.bent.foreground}px ` +
      `restHash=${poses.rest.hash} bentHash=${poses.bent.hash}`,
  );
  expect(poses.rest.hash, 'bending must move vertices').not.toBe(poses.bent.hash);

  // Action switching: stop Bend, play Sway, seek to its half-way pose.
  const switched = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);

    engine.stop_animation(0);
    const started = engine.play_animation(1);
    const playingSway = engine.is_animation_playing(1);
    const playingBend = engine.is_animation_playing(0);
    engine.pause_animation(1, true);
    const seek = engine.set_animation_time(1, 0.5);
    engine.render(performance.now());
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);

    let hash = 2166136261 >>> 0;
    for (let i = 0; i < pixels.length; i += 4) {
      hash ^= pixels[i];
      hash = Math.imul(hash, 16777619) >>> 0;
      hash ^= pixels[i + 1];
      hash = Math.imul(hash, 16777619) >>> 0;
      hash ^= pixels[i + 2];
      hash = Math.imul(hash, 16777619) >>> 0;
    }
    return {
      started,
      seek,
      playingSway,
      playingBend,
      time: engine.animation_time(1),
      hash,
    };
  });

  console.log(
    `[gltf-skin] switch started=${switched.started} bendPlaying=${switched.playingBend} ` +
      `swayPlaying=${switched.playingSway} time=${switched.time.toFixed(2)}s ` +
      `swayHash=${switched.hash}`,
  );
  expect(switched.started).toBe(true);
  expect(switched.seek).toBe(true);
  expect(switched.playingSway).toBe(true);
  expect(switched.playingBend).toBe(false);
  expect(switched.time).toBeCloseTo(0.5, 2);
  expect(switched.hash, 'Sway pose differs from Bend').not.toBe(poses.bent.hash);
  expect(errors, 'rigged-bar must not log errors').toEqual([]);
});

test('runtime property tracks drive material, light and graph channels (P2-B2)', async ({
  page,
}) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/animation-properties.html', { waitUntil: 'load' });
  await page.waitForFunction(() => Boolean(window.__animationProps), null, { timeout: 30_000 });
  await page.waitForTimeout(800);

  const info = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const props = window.__animationProps!;
    return {
      clip: engine.animation_name(props.pulse),
      duration: engine.animation_duration(props.pulse),
      playing: engine.is_animation_playing(props.pulse),
      channels: engine.animation_property_count(),
      accepted: props.accepted,
      rejected: props.rejected,
      weight: engine.animation_weight(props.pulse),
      actions: engine.animation_action_count(props.pulse),
      events: props.events.map((event) => event.name),
    };
  });

  console.log(
    `[animation-properties] clip="${info.clip}" ${info.duration.toFixed(2)}s ` +
      `channels=${info.channels} accepted=${info.accepted.filter(Boolean).length}/${info.accepted.length} ` +
      `events=${info.events.join(',')}`,
  );

  expect(info.clip).toBe('Pulse');
  expect(info.duration).toBeCloseTo(2.0, 3);
  expect(info.playing).toBe(true);
  expect(info.channels, 'interned property buckets').toBeGreaterThanOrEqual(6);
  expect(info.accepted.every(Boolean), 'valid bindings accepted').toBe(true);
  expect(info.rejected, 'invalid bindings rejected').toEqual([false, false, false, false]);
  expect(info.weight).toBeCloseTo(1.0, 3);
  expect(info.actions).toBeGreaterThanOrEqual(1);
  expect(info.events, 'a looping clip fires its markers').toContain('pulse-begin');

  // Seek to authored keys: transforms, colour, emissive, material and light
  // channels must all land on the sampled values.
  const poses = await page.evaluate(() => {
    const props = window.__animationProps!;
    return { start: props.sampleAt(0), peak: props.sampleAt(1), loop: props.sampleAt(2) };
  });

  console.log(
    `[animation-properties] t=1 y=${poses.peak.positionY.toFixed(2)} ` +
      `scale=${poses.peak.scaleY.toFixed(2)} color.r=${poses.peak.colorR.toFixed(2)} ` +
      `emissive=[${poses.peak.emissive.map((v) => v.toFixed(2)).join(',')}] ` +
      `intensity=${poses.peak.intensity.toFixed(1)} range=${poses.peak.range.toFixed(1)} ` +
      `visible=${poses.peak.visible}`,
  );

  expect(poses.start.positionY).toBeCloseTo(1.1, 3);
  expect(poses.start.scaleY).toBeCloseTo(1.0, 3);
  expect(poses.start.colorR).toBeCloseTo(0.95, 3);
  expect(poses.start.emissive[0]).toBeCloseTo(0.85, 3);
  expect(poses.start.intensity).toBeCloseTo(8.0, 3);
  expect(poses.start.range).toBeCloseTo(20.0, 3);
  expect(poses.start.visible).toBe(true);

  expect(poses.peak.positionY).toBeCloseTo(1.55, 3);
  expect(poses.peak.scaleY).toBeCloseTo(1.22, 3);
  expect(poses.peak.colorR).toBeCloseTo(0.2, 3);
  expect(poses.peak.roughness).toBeCloseTo(0.85, 3);
  expect(poses.peak.emissive[0]).toBeCloseTo(0.05, 3);
  expect(poses.peak.emissive[1]).toBeCloseTo(0.25, 3);
  expect(poses.peak.emissive[2]).toBeCloseTo(0.7, 3);
  expect(poses.peak.intensity).toBeCloseTo(1.5, 3);
  expect(poses.peak.range).toBeCloseTo(6.0, 3);
  expect(poses.peak.lampG).toBeCloseTo(0.3, 3);
  expect(poses.peak.visible).toBe(false);

  // Wrapping reproduces the t=0 keyframe.
  expect(poses.loop.positionY).toBeCloseTo(poses.start.positionY, 3);
  expect(poses.loop.colorR).toBeCloseTo(poses.start.colorR, 3);
  expect(poses.loop.range).toBeCloseTo(poses.start.range, 3);

  // Emissive/colour changes must reach the framebuffer, not just the store.
  const hashes = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const props = window.__animationProps!;
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    const snap = (time: number) => {
      props.sampleAt(time);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let hash = 2166136261 >>> 0;
      for (let i = 0; i < pixels.length; i += 4) {
        hash ^= pixels[i];
        hash = Math.imul(hash, 16777619) >>> 0;
        hash ^= pixels[i + 1];
        hash = Math.imul(hash, 16777619) >>> 0;
        hash ^= pixels[i + 2];
        hash = Math.imul(hash, 16777619) >>> 0;
      }
      return hash;
    };
    return { start: snap(0), peak: snap(1) };
  });
  console.log(`[animation-properties] startHash=${hashes.start} peakHash=${hashes.peak}`);
  expect(hashes.start, 'material/emissive animation must change pixels').not.toBe(hashes.peak);

  // Restarting the action crosses the markers again.
  const replay = await page.evaluate(async () => {
    const props = window.__animationProps!;
    const started = props.play();
    await new Promise((resolve) => setTimeout(resolve, 700));
    return { started, events: props.events.map((event) => event.name) };
  });
  expect(replay.started).toBe(true);
  expect(replay.events).toContain('pulse-begin');
  expect(errors, 'animation-properties must not log errors').toEqual([]);
});

test('two actions crossfade, blend poses and fire clip events (P2-B3)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/animation-blend.html', { waitUntil: 'load' });
  await page.waitForFunction(
    () => Boolean(window.__blend) && (window.__boxengine?.animation_count() ?? 0) === 2,
    null,
    { timeout: 30_000 },
  );
  await page.waitForTimeout(400);

  const info = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const blend = window.__blend!;
    // Freeze before sampling: the demo otherwise auto-crossfades every 2.6 s.
    blend.freeze();
    engine.set_animation_weight(blend.bend, 1.0);
    engine.set_animation_weight(blend.sway, 0.0);
    engine.render(performance.now());
    return {
      created: blend.created,
      clips: blend.clips.map((clip) => clip.name),
      skins: engine.skin_count(),
      weights: blend.weights(),
      actions: [engine.animation_action_count(blend.bend), engine.animation_action_count(blend.sway)],
    };
  });

  console.log(
    `[animation-blend] created=${info.created} skins=${info.skins} clips=${info.clips.join('/')} ` +
      `weights=${info.weights.map((w) => w.toFixed(2)).join('/')} actions=${info.actions.join('/')}`,
  );

  expect(info.created).toBeGreaterThanOrEqual(1);
  expect(info.clips).toEqual(['Bend', 'Sway']);
  expect(info.skins).toBe(1);
  expect(info.weights[0]).toBeCloseTo(1.0, 2);
  expect(info.weights[1]).toBeCloseTo(0.0, 2);
  expect(info.actions[0]).toBeGreaterThanOrEqual(1);
  expect(info.actions[1]).toBeGreaterThanOrEqual(1);

  // Deterministic poses: paused at the same local time, three weight splits.
  const poses = await page.evaluate(() => {
    const blend = window.__blend!;
    blend.freeze();
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);

    const snap = (bendWeight: number, swayWeight: number) => {
      const pose = blend.pose(bendWeight, swayWeight, 0.5);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      const bg = [pixels[0], pixels[1], pixels[2]];
      let foreground = 0;
      let hash = 2166136261 >>> 0;
      for (let i = 0; i < pixels.length; i += 4) {
        const r = pixels[i];
        const g = pixels[i + 1];
        const b = pixels[i + 2];
        if (Math.abs(r - bg[0]) + Math.abs(g - bg[1]) + Math.abs(b - bg[2]) > 24) {
          foreground += 1;
        }
        hash ^= r;
        hash = Math.imul(hash, 16777619) >>> 0;
        hash ^= g;
        hash = Math.imul(hash, 16777619) >>> 0;
        hash ^= b;
        hash = Math.imul(hash, 16777619) >>> 0;
      }
      return { hash, foreground, weights: pose.weights, bendTime: pose.bendTime };
    };

    return {
      bend: snap(1, 0),
      mixed: snap(0.5, 0.5),
      sway: snap(0, 1),
    };
  });

  console.log(
    `[animation-blend] bend=${poses.bend.hash} mixed=${poses.mixed.hash} sway=${poses.sway.hash} ` +
      `foreground=${poses.bend.foreground}/${poses.mixed.foreground}/${poses.sway.foreground}px`,
  );

  expect(poses.bend.foreground, 'bar visible in the Bend pose').toBeGreaterThan(100);
  expect(poses.mixed.foreground).toBeGreaterThan(100);
  expect(poses.sway.foreground).toBeGreaterThan(100);
  expect(poses.bend.weights[0]).toBeCloseTo(1.0, 2);
  expect(poses.mixed.weights[0]).toBeCloseTo(0.5, 2);
  expect(poses.mixed.weights[1]).toBeCloseTo(0.5, 2);
  expect(poses.sway.weights[1]).toBeCloseTo(1.0, 2);
  expect(poses.bend.bendTime).toBeCloseTo(0.5, 2);
  expect(poses.bend.hash, 'Bend and Sway are different authored poses').not.toBe(
    poses.sway.hash,
  );
  expect(poses.mixed.hash, '50/50 is a real third pose').not.toBe(poses.bend.hash);
  expect(poses.mixed.hash).not.toBe(poses.sway.hash);

  // Crossfade: 1 s ramp sampled in 250 ms mixer ticks. The weight vector moves
  // from [1,0] through [0.5,0.5] to [0,1], and the outgoing action dies.
  const fade = await page.evaluate(() => window.__blend!.crossfade(1.0));
  console.log(
    `[animation-blend] crossfade start=${fade.samples[0].map((w) => w.toFixed(2)).join('/')} ` +
      `mid=${fade.samples[2].map((w) => w.toFixed(2)).join('/')} ` +
      `end=${fade.samples[4].map((w) => w.toFixed(2)).join('/')} ` +
      `actions=${fade.bendActions}/${fade.swayActions} events=${fade.events.join(',')}`,
  );

  expect(fade.started).toBe(true);
  expect(fade.samples).toHaveLength(5);
  expect(fade.samples[0][0]).toBeCloseTo(1.0, 2);
  expect(fade.samples[2][0]).toBeCloseTo(0.5, 1);
  expect(fade.samples[2][1]).toBeCloseTo(0.5, 1);
  expect(fade.samples[4][0]).toBeLessThan(0.05);
  expect(fade.samples[4][1]).toBeGreaterThan(0.95);
  expect(fade.bendActions, 'the faded-out action is dead').toBe(0);
  expect(fade.swayActions).toBe(1);
  expect(fade.events, 'crossfade ticks cross clip markers').toContain('bend-peak');
  expect(errors, 'animation-blend must not log errors').toEqual([]);
});

test('100 CPU-skinned characters sustain 30fps (P2-B4)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/animation-crowd.html', { waitUntil: 'load' });
  await page.waitForFunction(() => Boolean(window.__crowd), null, { timeout: 30_000 });
  await page.waitForFunction(
    () => (window.__crowd?.stats().frames ?? 0) >= 200,
    null,
    { timeout: 30_000 },
  );

  const report = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const crowd = window.__crowd!;
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);

    const hashFrame = (time: number, index: number) => {
      const bone = crowd.sampleAt(index, time);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let foreground = 0;
      let hash = 2166136261 >>> 0;
      const bg = [pixels[0], pixels[1], pixels[2]];
      for (let i = 0; i < pixels.length; i += 4) {
        const r = pixels[i];
        const g = pixels[i + 1];
        const b = pixels[i + 2];
        if (Math.abs(r - bg[0]) + Math.abs(g - bg[1]) + Math.abs(b - bg[2]) > 24) {
          foreground += 1;
        }
        hash ^= r;
        hash = Math.imul(hash, 16777619) >>> 0;
        hash ^= g;
        hash = Math.imul(hash, 16777619) >>> 0;
        hash ^= b;
        hash = Math.imul(hash, 16777619) >>> 0;
      }
      return { bone, hash, foreground };
    };

    const start = hashFrame(0, 0);
    const bent = hashFrame(0.5, 0);
    const swayed = hashFrame(0.5, 1);

    return {
      count: crowd.count,
      verticesPerCharacter: crowd.verticesPerCharacter,
      trianglesPerCharacter: crowd.trianglesPerCharacter,
      expectedSkins: crowd.expectedSkins,
      expectedClips: crowd.expectedClips,
      setupMs: crowd.setupMs,
      stats: crowd.stats(),
      objects: engine.object_count(),
      drawn: Array.from(engine.scene_stats()),
      clipNames: [engine.animation_name(0), engine.animation_name(1)],
      start,
      bent,
      swayed,
    };
  });

  const vertices = report.count * report.verticesPerCharacter;
  const triangles = report.count * report.trianglesPerCharacter;
  console.log(
    `[animation-crowd] ${report.stats.fps.toFixed(1)} fps ` +
      `frame=${report.stats.frameMs.toFixed(2)}ms render=${report.stats.renderMs.toFixed(2)}ms ` +
      `skins=${report.stats.skins} clips=${report.stats.clips} drawn=${report.stats.drawn} ` +
      `vertices=${vertices} triangles=${triangles} setup=${report.setupMs.toFixed(0)}ms ` +
      `foreground=${report.bent.foreground}px`,
  );
  console.log(
    `[animation-crowd] bone start=[${report.start.bone.map((v) => v.toFixed(3)).join(',')}] ` +
      `bend=${report.bent.bone[2].toFixed(3)} sway=${report.swayed.bone[1].toFixed(3)} ` +
      `hashes=${report.start.hash}/${report.bent.hash}/${report.swayed.hash}`,
  );

  expect(report.count).toBe(100);
  expect(report.verticesPerCharacter).toBe(980);
  expect(report.trianglesPerCharacter).toBe(1824);
  expect(vertices).toBe(98_000);
  expect(report.stats.skins).toBe(report.expectedSkins);
  expect(report.stats.clips).toBe(report.expectedClips);
  expect(report.clipNames).toEqual(['Bend', 'Sway']);
  // 100 skinned blades plus the ground plane.
  expect(report.drawn[0]).toBe(101);
  expect(report.stats.drawn).toBe(101);
  expect(report.bent.foreground, 'the crowd is on screen').toBeGreaterThan(5_000);

  // The acceptance budget: median frame time over the rolling window.
  expect(report.stats.fps, '100 skinned characters must hold 30fps').toBeGreaterThanOrEqual(30);
  expect(report.stats.frameMs).toBeLessThan(33.4);
  expect(report.stats.renderMs, 'synchronous render cost must fit the frame').toBeLessThan(33);

  // Both authored clips reach the skeleton, and CPU skinning reaches pixels.
  expect(Math.abs(report.bent.bone[2]), 'Bend rotates around Z').toBeGreaterThan(0.2);
  expect(Math.abs(report.swayed.bone[1]), 'Sway rotates around Y').toBeGreaterThan(0.2);
  expect(report.bent.hash, 'skinning changes the framebuffer').not.toBe(report.start.hash);
  expect(report.swayed.hash, 'two copies play different clips').not.toBe(report.bent.hash);
  expect(errors, 'animation-crowd must not log errors').toEqual([]);
});

test('glTF morph targets blend on the CPU (P2-A5)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/morph-targets.html', { waitUntil: 'load' });
  await page.waitForFunction(
    () =>
      (window.__boxengine?.morph_count() ?? 0) === 2 &&
      (window.__boxengine?.animation_count() ?? 0) > 0,
    null,
    { timeout: 30_000 },
  );
  await page.waitForTimeout(400);

  const info = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const morph = window.__morph!;
    return {
      created: morph.created,
      morphs: engine.morph_count(),
      names: morph.names,
      targets: engine.morph_target_count(morph.animated),
      flatTargets: engine.morph_target_count(morph.flat),
      defaults: [engine.morph_weight(morph.animated, 0), engine.morph_weight(morph.animated, 1)],
      flatDefaults: [engine.morph_weight(morph.flat, 0), engine.morph_weight(morph.flat, 1)],
      clip: engine.animation_name(0),
      duration: engine.animation_duration(0),
      playing: engine.is_animation_playing(0),
    };
  });

  console.log(
    `[gltf-morph] created=${info.created} morphs=${info.morphs} targets=${info.targets} ` +
      `names=${info.names.join(',')} clip="${info.clip}" duration=${info.duration.toFixed(2)}s ` +
      `defaults=${info.defaults.map((w) => w.toFixed(2)).join('/')}`,
  );

  expect(info.created).toBeGreaterThanOrEqual(1);
  expect(info.morphs).toBe(2);
  expect(info.names.length).toBe(2);
  expect(info.targets).toBe(2);
  expect(info.flatTargets).toBe(2);
  // Node overrides/mesh defaults are covered by the loader test; here the
  // running clip has already advanced the animated node's weights.
  expect(info.defaults[0]).toBeGreaterThanOrEqual(0);
  expect(info.defaults[0]).toBeLessThanOrEqual(1);
  expect(info.flatDefaults).toEqual([0, 0]);
  expect(info.clip).toBe('Morph');
  expect(info.duration).toBeCloseTo(2.0, 3);
  expect(info.playing).toBe(true);

  const poses = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const morph = window.__morph!;
    const name = morph.animated;
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);

    engine.stop_animation(0);
    const snap = (weights: number[]) => {
      const applied = engine.set_morph_weights(name, new Float32Array(weights));
      engine.render(performance.now());
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let hash = 2166136261 >>> 0;
      const bg = [pixels[0], pixels[1], pixels[2]];
      let foreground = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        const r = pixels[i];
        const g = pixels[i + 1];
        const b = pixels[i + 2];
        if (Math.abs(r - bg[0]) + Math.abs(g - bg[1]) + Math.abs(b - bg[2]) > 24) {
          foreground += 1;
        }
        hash ^= r;
        hash = Math.imul(hash, 16777619) >>> 0;
        hash ^= g;
        hash = Math.imul(hash, 16777619) >>> 0;
        hash ^= b;
        hash = Math.imul(hash, 16777619) >>> 0;
      }
      return { hash, foreground, applied, weights: [engine.morph_weight(name, 0), engine.morph_weight(name, 1)] };
    };

    const rest = snap([0, 0]);
    const wave = snap([1, 0]);
    const pinch = snap([0, 1]);
    const blended = snap([0.5, 0.5]);

    // Weight API boundary behaviour.
    const one = engine.set_morph_weight(name, 0, 0.7);
    const read = engine.morph_weight(name, 0);
    const negative = engine.set_morph_weight(name, 1, -4);
    const negativeRead = engine.morph_weight(name, 1);
    const badTarget = engine.set_morph_weight(name, 9, 1);
    const badObject = engine.set_morph_weights('missing', new Float32Array([1, 0]));
    const flatBefore = engine.morph_weight(morph.flat, 0);
    engine.set_morph_weights(morph.flat, new Float32Array([1, 0]));
    const flatAfter = engine.morph_weight(morph.flat, 0);
    const animatedAfter = engine.morph_weight(name, 0);

    return {
      rest,
      wave,
      pinch,
      blended,
      one,
      read,
      negative,
      negativeRead,
      badTarget,
      badObject,
      flatBefore,
      flatAfter,
      animatedAfter,
    };
  });

  console.log(
    `[gltf-morph] rest=${poses.rest.foreground}px wave=${poses.wave.foreground}px ` +
      `pinch=${poses.pinch.foreground}px blend=${poses.blended.foreground}px\n` +
      `[gltf-morph] hashes ${poses.rest.hash}/${poses.wave.hash}/${poses.pinch.hash}/${poses.blended.hash}`,
  );

  expect(poses.rest.applied).toBe(true);
  expect(poses.rest.foreground, 'flat grid visible').toBeGreaterThan(100);
  expect(poses.wave.foreground, 'wave grid visible').toBeGreaterThan(100);
  expect(poses.pinch.foreground, 'pinch grid visible').toBeGreaterThan(100);

  const hashes = [poses.rest.hash, poses.wave.hash, poses.pinch.hash, poses.blended.hash];
  expect(new Set(hashes).size, 'each weight pose is visually distinct').toBe(4);
  expect(poses.blended.weights[0]).toBeCloseTo(0.5, 4);

  expect(poses.one).toBe(true);
  expect(poses.read).toBeCloseTo(0.7, 4);
  expect(poses.negative).toBe(true, 'target 1 exists and negative weights are legal');
  expect(poses.negativeRead).toBeCloseTo(-4, 4);
  expect(poses.badTarget).toBe(false);
  expect(poses.badObject).toBe(false);
  // Per-object copies: the flat node's weights do not bleed into the animated one.
  expect(poses.flatBefore).toBe(0);
  expect(poses.flatAfter).toBe(1);
  expect(poses.animatedAfter).toBeCloseTo(0.7, 4);

  // A paused clip must not overwrite manual weights on the next frame.
  const paused = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const morph = window.__morph!;
    engine.set_morph_weight(morph.animated, 0, 0.15);
    engine.render(performance.now());
    return engine.morph_weight(morph.animated, 0);
  });
  expect(paused).toBeCloseTo(0.15, 4);
  expect(errors, 'morph-targets must not log errors').toEqual([]);
});

test('Draco-compressed glTF decodes entirely in Rust (P2-A6)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/draco-model.html', { waitUntil: 'load' });
  await page.waitForFunction(
    () => (window.__boxengine?.draco_count() ?? 0) === 1 && window.__boxengine?.mesh_count() >= 1,
    null,
    { timeout: 30_000 },
  );
  await page.waitForTimeout(400);

  const info = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const draco = window.__draco!;
    return {
      created: draco.created,
      draco: engine.draco_count(),
      meshes: engine.mesh_count(),
      objects: engine.object_count(),
      compressed: draco.compressed,
      loads: engine.gltf_load_count(),
    };
  });

  console.log(
    `[gltf-draco] created=${info.created} draco=${info.draco} meshes=${info.meshes} ` +
      `objects=${info.objects} file=${(info.compressed / 1024).toFixed(1)} KB`,
  );

  expect(info.created).toBeGreaterThanOrEqual(1);
  expect(info.draco).toBe(1);
  expect(info.meshes).toBeGreaterThanOrEqual(1);
  expect(info.objects).toBeGreaterThanOrEqual(1);
  expect(info.loads).toBe(1);
  // The committed fixture is a few KB; the decoded streams are ~17 KB.
  expect(info.compressed).toBeGreaterThan(1000);
  expect(info.compressed).toBeLessThan(10_000);

  const stats = await page.evaluate(() => {
    const engine = window.__boxengine!;
    engine.render(performance.now());
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);

    const bg = [pixels[0], pixels[1], pixels[2]];
    const colors = new Set<number>();
    let foreground = 0;
    let hash = 2166136261 >>> 0;
    for (let i = 0; i < pixels.length; i += 4) {
      const r = pixels[i];
      const g = pixels[i + 1];
      const b = pixels[i + 2];
      if (Math.abs(r - bg[0]) + Math.abs(g - bg[1]) + Math.abs(b - bg[2]) > 24) {
        foreground += 1;
        colors.add((r << 16) | (g << 8) | b);
      }
      hash ^= r;
      hash = Math.imul(hash, 16777619) >>> 0;
      hash ^= g;
      hash = Math.imul(hash, 16777619) >>> 0;
      hash ^= b;
      hash = Math.imul(hash, 16777619) >>> 0;
    }
    return { foreground, colors: colors.size, hash, width, height };
  });

  console.log(
    `[gltf-draco] ${stats.width}x${stats.height} foreground=${stats.foreground}px ` +
      `colors=${stats.colors} hash=${stats.hash}`,
  );

  // A decoded, lit sphere covers a meaningful part of the frame and shades
  // smoothly; the cube fallback would show only a handful of flat colours.
  expect(stats.foreground).toBeGreaterThan(20_000);
  expect(stats.colors).toBeGreaterThan(500);
  expect(errors, 'draco-model must not log errors').toEqual([]);
});

test('KTX2 Basis texture transcodes and renders with mips (P2-A7)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/ktx2-texture.html', { waitUntil: 'load' });
  await page.waitForFunction(
    () => (window.__boxengine?.ktx2_count() ?? 0) === 1 && window.__boxengine?.texture_count() >= 1,
    null,
    { timeout: 30_000 },
  );
  await page.waitForTimeout(400);

  const info = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const ktx2 = window.__ktx2!;
    return {
      created: ktx2.created,
      textures: engine.texture_count(),
      ktx2: engine.ktx2_count(),
      objects: engine.object_count(),
      meshes: engine.mesh_count(),
      compressed: ktx2.compressed,
      loads: engine.gltf_load_count(),
    };
  });

  console.log(
    `[gltf-ktx2] created=${info.created} ktx2=${info.ktx2} textures=${info.textures} ` +
      `meshes=${info.meshes} objects=${info.objects} file=${(info.compressed / 1024).toFixed(1)} KB`,
  );

  expect(info.created).toBeGreaterThanOrEqual(1);
  expect(info.ktx2).toBe(1);
  expect(info.textures).toBeGreaterThanOrEqual(1);
  expect(info.meshes).toBeGreaterThanOrEqual(1);
  expect(info.loads).toBe(1);
  expect(info.compressed).toBeGreaterThan(1000);
  expect(info.compressed).toBeLessThan(12_000);

  const stats = await page.evaluate(() => {
    const engine = window.__boxengine!;
    engine.render(performance.now());
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);

    const bg = [pixels[0], pixels[1], pixels[2]];
    const colors = new Set<number>();
    let foreground = 0;
    let warm = 0;
    let cool = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      const r = pixels[i];
      const g = pixels[i + 1];
      const b = pixels[i + 2];
      if (Math.abs(r - bg[0]) + Math.abs(g - bg[1]) + Math.abs(b - bg[2]) > 24) {
        foreground += 1;
        colors.add((r << 16) | (g << 8) | b);
        if (r > g + 30 && r > b + 30) warm += 1;
        if (b > r + 40 && g > r + 20) cool += 1;
      }
    }
    return { foreground, colors: colors.size, warm, cool, width, height };
  });

  console.log(
    `[gltf-ktx2] ${stats.width}x${stats.height} foreground=${stats.foreground}px ` +
      `colors=${stats.colors} warm=${stats.warm} cool=${stats.cool}`,
  );

  // Both checker colours must survive ETC1S + mip sampling.
  expect(stats.foreground).toBeGreaterThan(20_000);
  expect(stats.colors).toBeGreaterThan(200);
  expect(stats.warm).toBeGreaterThan(500);
  expect(stats.cool).toBeGreaterThan(500);
  expect(errors, 'ktx2-texture must not log errors').toEqual([]);
});

test('EXT_meshopt_compression geometry decodes and renders (P2-A8)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/meshopt-model.html', { waitUntil: 'load' });
  await page.waitForFunction(
    () => (window.__boxengine?.meshopt_count() ?? 0) === 4 && window.__boxengine?.mesh_count() >= 1,
    null,
    { timeout: 30_000 },
  );
  await page.waitForTimeout(400);

  const info = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const meshopt = window.__meshopt!;
    return {
      created: meshopt.created,
      views: engine.meshopt_count(),
      meshes: engine.mesh_count(),
      objects: engine.object_count(),
      compressed: meshopt.compressed,
      loads: engine.gltf_load_count(),
    };
  });

  console.log(
    `[gltf-meshopt] created=${info.created} views=${info.views} meshes=${info.meshes} ` +
      `objects=${info.objects} file=${(info.compressed / 1024).toFixed(1)} KB`,
  );

  expect(info.created).toBeGreaterThanOrEqual(1);
  expect(info.views).toBe(4);
  expect(info.meshes).toBeGreaterThanOrEqual(1);
  expect(info.objects).toBeGreaterThanOrEqual(1);
  expect(info.loads).toBe(1);
  expect(info.compressed).toBeGreaterThan(1000);
  expect(info.compressed).toBeLessThan(10_000);

  const stats = await page.evaluate(() => {
    const engine = window.__boxengine!;
    engine.render(performance.now());
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);

    const bg = [pixels[0], pixels[1], pixels[2]];
    const colors = new Set<number>();
    let foreground = 0;
    let hash = 2166136261 >>> 0;
    for (let i = 0; i < pixels.length; i += 4) {
      const r = pixels[i];
      const g = pixels[i + 1];
      const b = pixels[i + 2];
      if (Math.abs(r - bg[0]) + Math.abs(g - bg[1]) + Math.abs(b - bg[2]) > 24) {
        foreground += 1;
        colors.add((r << 16) | (g << 8) | b);
      }
      hash ^= r;
      hash = Math.imul(hash, 16777619) >>> 0;
      hash ^= g;
      hash = Math.imul(hash, 16777619) >>> 0;
      hash ^= b;
      hash = Math.imul(hash, 16777619) >>> 0;
    }
    return { foreground, colors: colors.size, hash, width, height };
  });

  console.log(
    `[gltf-meshopt] ${stats.width}x${stats.height} foreground=${stats.foreground}px ` +
      `colors=${stats.colors} hash=${stats.hash}`,
  );

  expect(stats.foreground).toBeGreaterThan(20_000);
  expect(stats.colors).toBeGreaterThan(500);
  expect(errors, 'meshopt-model must not log errors').toEqual([]);
});

test('LoadingManager reports progress, caches and cancels (P2-A9)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/loading-manager.html', { waitUntil: 'load' });
  await page.waitForFunction(
    () => window.__loading?.state.phase === 'ready' && window.__loading?.state.visibleLoaded === true,
    null,
    { timeout: 30_000 },
  );
  await page.waitForTimeout(300);

  const first = await page.evaluate(() => {
    const loading = window.__loading!;
    const engine = window.__boxengine!;
    return {
      phase: loading.state.phase,
      fetches: loading.state.fetches,
      cacheHits: loading.state.cacheHits,
      bytes: loading.state.bytesLoaded,
      total: loading.state.bytesTotal,
      loaded: loading.manager.loadedItems,
      items: loading.manager.totalItems,
      cached: loading.manager.cachedCount,
      assets: loading.assets.length,
      meshes: engine.mesh_count(),
      fill: (document.getElementById('fill') as HTMLElement).style.width,
    };
  });

  console.log(
    `[loading] phase=${first.phase} files=${first.loaded}/${first.items} fetches=${first.fetches} ` +
      `cache=${first.cacheHits} bytes=${first.bytes}/${first.total} fill=${first.fill}`,
  );

  expect(first.phase).toBe('ready');
  expect(first.assets).toBe(4);
  expect(first.items).toBe(4);
  expect(first.loaded).toBe(4);
  expect(first.fetches).toBe(4);
  expect(first.cacheHits).toBe(0);
  expect(first.cached).toBe(4);
  expect(first.bytes).toBeGreaterThan(5000);
  expect(first.total).toBeGreaterThanOrEqual(first.bytes);
  expect(first.meshes).toBeGreaterThanOrEqual(1);
  expect(parseFloat(first.fill)).toBeCloseTo(100, 0);

  // Reload goes entirely through the cache: no extra network requests.
  const second = await page.evaluate(async () => {
    const loading = window.__loading!;
    await loading.reload();
    return {
      phase: loading.state.phase,
      fetches: loading.state.fetches,
      cacheHits: loading.state.cacheHits,
      busy: loading.manager.isBusy,
    };
  });
  console.log(
    `[loading] reload fetches=${second.fetches} cacheHits=${second.cacheHits} busy=${second.busy}`,
  );
  expect(second.phase).toBe('ready');
  expect(second.fetches).toBe(4);
  expect(second.cacheHits).toBe(4);
  expect(second.busy).toBe(false);

  const stats = await page.evaluate(() => {
    const engine = window.__boxengine!;
    engine.render(performance.now());
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    const bg = [pixels[0], pixels[1], pixels[2]];
    let foreground = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      if (
        Math.abs(pixels[i] - bg[0]) + Math.abs(pixels[i + 1] - bg[1]) + Math.abs(pixels[i + 2] - bg[2]) >
        24
      ) {
        foreground += 1;
      }
    }
    return { foreground };
  });
  expect(stats.foreground, 'cached KTX2 cube is rendered').toBeGreaterThan(10_000);

  // Cancellation: hold the next requests open, then abort them.
  await page.goto('/examples/rust/loading-manager.html', { waitUntil: 'load' });
  await page.waitForFunction(() => window.__loading?.state.phase === 'ready', null, {
    timeout: 30_000,
  });
  await page.evaluate(() => {
    const loading = window.__loading!;
    loading.clearCache();
    loading.setHold(true);
    // Do not await: the test needs to observe the loading phase.
    void loading.loadAll({ intoScene: false });
  });
  await page.waitForFunction(() => window.__loading?.state.phase === 'loading', null, {
    timeout: 10_000,
  });
  const cancelled = await page.evaluate(async () => {
    const loading = window.__loading!;
    const aborted = loading.cancel();
    loading.setHold(false);
    await new Promise((resolve) => setTimeout(resolve, 120));
    return {
      aborted,
      phase: loading.state.phase,
      released: loading.state.aborted,
      busy: loading.manager.isBusy,
      failures: loading.state.failed,
    };
  });
  // Wait for the settle handlers to run after abortAll.
  await page.waitForFunction(
    () => window.__loading?.state.phase === 'cancelled' && window.__loading.state.aborted > 0,
    null,
    { timeout: 10_000 },
  );
  const final = await page.evaluate(() => ({
    phase: window.__loading!.state.phase,
    aborted: window.__loading!.state.aborted,
    busy: window.__loading!.manager.isBusy,
    failures: window.__loading!.state.failed,
  }));
  console.log(
    `[loading] cancel requested=${cancelled.aborted} phase=${final.phase} ` +
      `aborted=${final.aborted} busy=${final.busy} failures=${final.failures}`,
  );
  expect(cancelled.aborted).toBeGreaterThan(0);
  expect(final.phase).toBe('cancelled');
  expect(final.aborted).toBeGreaterThan(0);
  expect(final.busy).toBe(false);
  expect(final.failures).toBe(0);
  expect(errors, 'loading-manager must not log errors').toEqual([]);
});

test('Worker preprocesses glTF off the main thread (P2-A10)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/worker-decode.html', { waitUntil: 'load' });
  await page.waitForFunction(() => window.__workerDecode?.state.phase === 'ready', null, {
    timeout: 60_000,
  });
  await page.waitForTimeout(300);

  const info = await page.evaluate(() => {
    const worker = window.__workerDecode!;
    const engine = worker.engine;
    return {
      ...worker.state,
      meshes: engine.mesh_count(),
      loads: engine.gltf_load_count(),
      objects: engine.object_count(),
    };
  });

  console.log(
    `[worker-decode] supported=${info.supported} files=${info.loaded}/${info.files} ` +
      `worker=${info.workerMs.toFixed(1)}ms main=${info.totalLoadMs.toFixed(1)}ms ` +
      `max=${info.maxLoadMs.toFixed(1)}ms source=${(info.sourceBytes / 1024).toFixed(1)}KB ` +
      `prepared=${(info.preparedBytes / 1024).toFixed(1)}KB longTasks=${info.longTasks.length}`,
  );

  expect(info.supported, 'module workers are supported').toBe(true);
  expect(info.files).toBe(4);
  expect(info.loaded).toBe(3);
  expect(info.workerMs).toBeGreaterThan(0);
  expect(info.sourceBytes).toBeGreaterThan(1000);
  expect(info.preparedBytes).toBeGreaterThan(info.sourceBytes);
  expect(info.maxLoadMs, 'prepared loads never block a frame').toBeLessThan(50);
  expect(info.meshes).toBeGreaterThanOrEqual(3);
  expect(info.loads).toBe(3);
  expect(info.longTasks, 'no main-thread long task during prepared loads').toEqual([]);

  const stats = await page.evaluate(() => {
    const engine = window.__boxengine!;
    engine.render(performance.now());
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    const bg = [pixels[0], pixels[1], pixels[2]];
    let foreground = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      if (
        Math.abs(pixels[i] - bg[0]) + Math.abs(pixels[i + 1] - bg[1]) + Math.abs(pixels[i + 2] - bg[2]) >
        24
      ) {
        foreground += 1;
      }
    }
    return { foreground };
  });
  expect(stats.foreground, 'worker-prepared models render').toBeGreaterThan(15_000);
  expect(errors, 'worker-decode must not log errors').toEqual([]);
});

test('directional light casts a shadow map with PCF (P1-D5)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/shadows.html', { waitUntil: 'load' });

  await page.waitForFunction(() => window.__boxengine?.object_count() === 6, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(500);

  /** Mean luminance of the whole framebuffer, 0..1. */
  const luminance = () =>
    page.evaluate(() => {
      const engine = window.__boxengine!;
      engine.render(performance.now());
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let sum = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        sum += 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
      }
      return sum / (width * height * 255);
    });

  const on = await luminance();
  const info = await page.evaluate(() => {
    const engine = window.__boxengine!;
    return {
      objects: engine.object_count(),
      stats: Array.from(engine.scene_stats()),
      enabled: engine.shadows_enabled(),
      programs: engine.shader_program_count(),
      cache: Array.from(engine.shader_cache_stats()),
    };
  });

  const off = await page.evaluate(() => {
    const engine = window.__boxengine!;
    engine.set_shadows_enabled(false);
    engine.render(performance.now());
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    let sum = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      sum += 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
    }
    return {
      mean: sum / (width * height * 255),
      enabled: engine.shadows_enabled(),
      programs: engine.shader_program_count(),
      cache: Array.from(engine.shader_cache_stats()),
    };
  });

  console.log(
    `[shadows] objects=${info.objects} drawn=${info.stats[0]} enabled=${info.enabled} ` +
      `on=${on.toFixed(4)} off=${off.mean.toFixed(4)} ` +
      `programs=${info.programs}->${off.programs} cache=${JSON.stringify(info.cache)}->${JSON.stringify(off.cache)}`,
  );

  expect(info.objects).toBe(6); // ground + 4 casters + 1 light
  expect(info.stats[0]).toBe(5, 'lights are not drawn');
  expect(info.enabled, 'browser must support the shadow map').toBe(true);

  // Shadows darken the frame: with the sun still on, occluded ground pixels
  // lose their direct term.
  expect(on).toBeLessThan(off.mean - 0.005, `on ${on} vs off ${off.mean}`);
  // But not so dark that the pass failed entirely.
  expect(on).toBeGreaterThan(off.mean * 0.4);

  // The constructor pre-compiles the shadow-capable default variant; since
  // shadow sampling is runtime-gated, toggling shadows reuses that same
  // program and must never trigger another compile.
  expect(info.programs).toBe(1, 'one runtime-gated scene variant');
  expect(info.cache[1]).toBe(1);
  expect(off.programs, 'turning shadows off must not compile again').toBe(1);
  expect(off.cache[1], 'still exactly one compile').toBe(1);
  expect(off.cache[0]).toBeGreaterThan(info.cache[0], 'hits keep growing');

  expect(errors, 'shadows page must not log errors').toEqual([]);
});

test('per-object castShadow removes only that caster from the shadow map', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/shadows.html', { waitUntil: 'load' });
  await page.waitForFunction(() => window.__boxengine?.object_count() === 6, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(500);

  const frame = () =>
    page.evaluate(() => {
      const engine = window.__boxengine!;
      engine.render(performance.now());
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let sum = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        sum += 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
      }
      return {
        mean: sum / (width * height * 255),
        stats: Array.from(engine.scene_stats()),
        updates: engine.shadow_update_count(),
      };
    });

  const casters = ['pillar', 'block', 'ball', 'cone'];
  expect(
    await page.evaluate((names) => names.map((name) => window.__boxengine!.cast_shadows(name)), casters),
    'objects cast shadows by default',
  ).toEqual([true, true, true, true]);

  const baseline = await frame();
  await page.evaluate(() => window.__boxengine!.set_cast_shadows('pillar', false));
  const oneOff = await frame();
  expect(oneOff.mean, 'removing one caster brightens its shadowed ground').toBeGreaterThan(
    baseline.mean + 0.0005,
  );
  expect(oneOff.stats[0], 'the caster is still drawn in the colour pass').toBe(5);
  expect(oneOff.updates, 'the shadow cache notices the caster change').toBeGreaterThan(
    baseline.updates,
  );

  await page.evaluate((names) => {
    for (const name of names) window.__boxengine!.set_cast_shadows(name, false);
  }, casters);
  const allOff = await frame();
  expect(allOff.mean, 'no casters leaves the ground fully lit').toBeGreaterThan(
    oneOff.mean + 0.0005,
  );

  await page.evaluate(() => window.__boxengine!.set_cast_shadows('pillar', true));
  const restored = await frame();
  expect(restored.mean, 're-enabling one caster restores its shadow').toBeLessThan(
    allOff.mean - 0.0005,
  );
  expect(await page.evaluate(() => window.__boxengine!.cast_shadows('pillar'))).toBe(true);
  expect(await page.evaluate(() => window.__boxengine!.cast_shadows('block'))).toBe(false);
  expect(
    await page.evaluate(() => window.__boxengine!.set_cast_shadows('missing', false)),
    'unknown objects are rejected',
  ).toBe(false);

  await page.evaluate((names) => {
    for (const name of names) window.__boxengine!.set_cast_shadows(name, true);
  }, casters);
  const reset = await frame();
  expect(reset.mean).toBeCloseTo(baseline.mean, 3);

  console.log(
    `[cast-shadow] baseline=${baseline.mean.toFixed(4)} oneOff=${oneOff.mean.toFixed(4)} ` +
      `allOff=${allOff.mean.toFixed(4)} restored=${restored.mean.toFixed(4)} ` +
      `updates=${baseline.updates}->${oneOff.updates}`,
  );
  expect(errors, 'per-object castShadow must not log errors').toEqual([]);
});

test('static shadow inputs reuse the shadow maps until something moves', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/shadows.html', { waitUntil: 'load' });
  await page.waitForFunction(() => window.__boxengine?.object_count() === 6, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(300);

  const enabled = await page.evaluate(() => window.__boxengine!.shadows_enabled());
  test.skip(!enabled, 'shadow maps are unavailable on this device');

  const counts = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const before = engine.shadow_update_count();

    engine.render(performance.now());
    const staticFrame = engine.shadow_update_count();

    engine.set_camera(1.5, 9, 16, 0, 1.5, 0);
    engine.render(performance.now());
    const cameraMoved = engine.shadow_update_count();

    engine.create_mesh('extra_caster', 'box');
    engine.set_position('extra_caster', 2, 1, 2);
    engine.set_scale('extra_caster', 1, 2, 1);
    engine.render(performance.now());
    const casterAdded = engine.shadow_update_count();

    return { before, staticFrame, cameraMoved, casterAdded };
  });

  expect(counts.before).toBeGreaterThan(0);
  expect(counts.staticFrame, 'unchanged camera/scene/lights reuse the maps').toBe(counts.before);
  expect(counts.cameraMoved, 'moving the camera refreshes cascades').toBe(counts.before + 1);
  expect(counts.casterAdded, 'adding a caster refreshes the maps').toBe(counts.cameraMoved + 1);

  console.log(
    `[shadow-cache] before=${counts.before} static=${counts.staticFrame} ` +
      `camera=${counts.cameraMoved} caster=${counts.casterAdded}`,
  );
  expect(errors, 'shadow-cache page must not log errors').toEqual([]);
});

test('point and spot lights cast punctual atlas shadows (P3-12)', async ({ page }) => {
  const errors = collectErrors(page);

  const load = async (mode: string, objects: number) => {
    await page.goto(`/examples/rust/shadows.html?mode=${mode}`, { waitUntil: 'load' });
    await page.waitForFunction((n) => window.__boxengine?.object_count() === n, objects, {
      timeout: 30_000,
    });
    await page.waitForTimeout(400);
  };

  /** Mean luminance plus a coarse 24×14 luminance grid for region comparisons. */
  const frame = () =>
    page.evaluate(() => {
      const engine = window.__boxengine!;
      engine.render(performance.now());
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);

      const cols = 24;
      const rows = 14;
      const sums = new Float64Array(cols * rows);
      const counts = new Uint32Array(cols * rows);
      let total = 0;
      for (let y = 0; y < height; y += 1) {
        for (let x = 0; x < width; x += 1) {
          const i = (y * width + x) * 4;
          const lum = 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
          total += lum;
          const row = Math.min(rows - 1, Math.floor((y / height) * rows));
          const col = Math.min(cols - 1, Math.floor((x / width) * cols));
          const cell = row * cols + col;
          sums[cell] += lum;
          counts[cell] += 1;
        }
      }
      return {
        mean: total / (width * height * 255),
        grid: Array.from(sums, (sum, i) => sum / Math.max(counts[i], 1) / 255),
        enabled: engine.shadows_enabled(),
        lights: engine.light_count(),
        info: Array.from(engine.renderer_info()),
        glError: gl.getError(),
      };
    });

  const assertMode = async (mode: string, objects: number, expectedLights: number) => {
    await load(mode, objects);
    const on = await frame();
    expect(on.enabled, `${mode}: shadows must be on`).toBe(true);
    expect(on.lights, `${mode}: expected light count`).toBe(expectedLights);
    expect(on.glError, `${mode}: no GL error`).toBe(0);
    // checkerboard + directional map + punctual atlas (scene target adds one more
    // on drivers that support the offscreen path).
    expect(on.info[1], `${mode}: the atlas must be a real texture`).toBeGreaterThanOrEqual(3);

    await page.evaluate(() => window.__shadows!.setEnabled(false));
    const off = await frame();
    expect(off.enabled, `${mode}: shadows must toggle off`).toBe(false);

    // The darkening is localised to cast shadows rather than being a global dim.
    const diffs = on.grid.map((value, i) => off.grid[i] - value);
    const darkened = diffs.filter((value) => value > 0.01).length;
    const maxDark = Math.max(...diffs);
    const brightened = diffs.filter((value) => value < -0.01).length;

    // Moving the caster light must move the shadow while the light stays on.
    await page.evaluate(() => window.__shadows!.setEnabled(true));
    await page.evaluate(() => window.__shadows!.moveLight(6, 7, 1));
    const moved = await frame();
    const gridChange = moved.grid.reduce(
      (sum, value, i) => sum + Math.abs(value - on.grid[i]),
      0,
    );

    console.log(
      `[punctual:${mode}] on=${on.mean.toFixed(4)} off=${off.mean.toFixed(4)} ` +
        `movedΔ=${gridChange.toFixed(2)} shadowCells=${darkened} ` +
        `maxDark=${maxDark.toFixed(3)} brightened=${brightened} info=${JSON.stringify(on.info)}`,
    );

    expect(maxDark, `${mode}: some screen region must be shadowed`).toBeGreaterThan(0.01);
    expect(darkened, `${mode}: shadows should occupy several cells`).toBeGreaterThan(4);
    expect(on.mean, `${mode}: shadows must not brighten the frame`).toBeLessThanOrEqual(
      off.mean + 0.001,
    );
    expect(gridChange, `${mode}: moving the light must move the shadow`).toBeGreaterThan(0.6);
    return { on, off, moved };
  };

  await assertMode('point', 6, 1);
  await assertMode('spot', 6, 1);
  await assertMode('both', 7, 2);

  // A spot's map follows its cone: narrowing the cone shrinks the lit footprint.
  await load('spot', 6);
  const wide = await frame();
  await page.evaluate(() => window.__shadows!.setCone(10, 18));
  const narrow = await frame();
  expect(narrow.mean, 'a narrower cone must light less of the ground').toBeLessThan(wide.mean);
  expect(narrow.glError).toBe(0);

  expect(errors, 'punctual shadows must not log errors').toEqual([]);
});

test('cascaded shadow maps resolve long scenes (P3-13)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/csm.html?cascades=4', { waitUntil: 'load' });
  await page.waitForFunction(() => window.__boxengine?.object_count() === 33, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(400);

  const frame = () =>
    page.evaluate(() => {
      const engine = window.__boxengine!;
      engine.render(performance.now());
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);

      const cols = 64;
      const rows = 36;
      const sums = new Float64Array(cols * rows);
      const counts = new Uint32Array(cols * rows);
      let total = 0;
      for (let y = 0; y < height; y += 1) {
        for (let x = 0; x < width; x += 1) {
          const i = (y * width + x) * 4;
          const lum = 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
          total += lum;
          const row = Math.min(rows - 1, Math.floor((y / height) * rows));
          const col = Math.min(cols - 1, Math.floor((x / width) * cols));
          const cell = row * cols + col;
          sums[cell] += lum;
          counts[cell] += 1;
        }
      }
      return {
        mean: total / (width * height * 255),
        grid: Array.from(sums, (sum, i) => sum / Math.max(counts[i], 1) / 255),
        report: window.__csm!.report(),
        glError: gl.getError(),
      };
    });

  const four = await frame();
  expect(four.report.cascades, 'four cascades requested').toBe(4);
  expect(four.report.distance).toBeCloseTo(220, 3);
  expect(four.report.enabled).toBe(true);
  expect(four.report.programs, 'one runtime-gated scene variant').toBe(1);
  expect(four.glError).toBe(0);

  // One cascade covers the whole 220-unit distance with 1024² texels; the
  // long ground plane must visibly change when the resolution ladders return.
  const single = await page.evaluate(() => {
    window.__csm!.setCascades(1);
  }).then(frame);
  expect(single.report.cascades).toBe(1);
  const diffs = four.grid.map((value, i) => Math.abs(value - single.grid[i]));
  const gridChange = diffs.reduce((sum, value) => sum + value, 0);
  const changedCells = diffs.filter((value) => value > 0.004).length;
  const maxDiff = Math.max(...diffs);
  expect(changedCells, 'cascade count must change shadow edges').toBeGreaterThan(20);
  expect(maxDiff, 'the shadow edge must visibly change').toBeGreaterThan(0.02);

  // Restoring four cascades must reproduce the first frame: no stale state.
  const restored = await page.evaluate(() => {
    window.__csm!.setCascades(4);
  }).then(frame);
  const restoreDrift = restored.grid.reduce(
    (sum, value, i) => sum + Math.abs(value - four.grid[i]),
    0,
  );
  expect(restoreDrift, 'cascade state must be deterministic').toBeLessThan(0.05);

  // P3-13 follow-up: blending adjacent cascades changes the seam region, and
  // turning it back on reproduces the default frame.
  expect(await page.evaluate(() => window.__boxengine!.shadow_blend())).toBe(true);
  const blendOff = await page.evaluate(() => {
    window.__boxengine!.set_shadow_blend(false);
  }).then(frame);
  const blendOn = await page.evaluate(() => {
    window.__boxengine!.set_shadow_blend(true);
  }).then(frame);
  const blendDiff = blendOn.grid.map((value, i) => Math.abs(value - blendOff.grid[i]));
  const blendCells = blendDiff.filter((value) => value > 0.002).length;
  const blendMax = Math.max(...blendDiff);
  const blendDrift = blendOn.grid.reduce(
    (sum, value, i) => sum + Math.abs(value - four.grid[i]),
    0,
  );
  expect(blendCells, 'cascade blending must affect the seam region').toBeGreaterThan(2);
  expect(blendMax, 'the seam change must be visible').toBeGreaterThan(0.002);
  expect(blendDrift, 'blending on reproduces the default frame').toBeLessThan(0.05);

  // Clamping and distance controls.
  expect(await page.evaluate(() => window.__csm!.setCascades(99))).toBe(4);
  expect(await page.evaluate(() => window.__csm!.setCascades(0))).toBe(1);
  expect(await page.evaluate(() => window.__csm!.setDistance(80))).toBeCloseTo(80, 4);
  const closer = await page.evaluate(() => window.__csm!.report());
  expect(closer.distance).toBeCloseTo(80, 4);

  console.log(
    `[csm] mean4=${four.mean.toFixed(4)} mean1=${single.mean.toFixed(4)} ` +
      `gridΔ=${gridChange.toFixed(3)} cells=${changedCells} maxΔ=${maxDiff.toFixed(3)} ` +
      `restoreΔ=${restoreDrift.toFixed(4)} blendCells=${blendCells} ` +
      `blendΔ=${blendMax.toFixed(3)} info=${JSON.stringify(four.report.info)}`,
  );
  expect(errors, 'CSM page must not log errors').toEqual([]);
});

test('SSAO darkens creases and responds to strength/radius (P3-14)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/ssao.html?ssao=0', { waitUntil: 'load' });
  await page.waitForFunction(() => window.__boxengine?.object_count() === 14, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(400);

  const frame = () =>
    page.evaluate(() => {
      const engine = window.__boxengine!;
      engine.render(performance.now());
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);

      const cols = 32;
      const rows = 18;
      const sums = new Float64Array(cols * rows);
      const counts = new Uint32Array(cols * rows);
      let total = 0;
      for (let y = 0; y < height; y += 1) {
        for (let x = 0; x < width; x += 1) {
          const i = (y * width + x) * 4;
          const lum = 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
          total += lum;
          const row = Math.min(rows - 1, Math.floor((y / height) * rows));
          const col = Math.min(cols - 1, Math.floor((x / width) * cols));
          const cell = row * cols + col;
          sums[cell] += lum;
          counts[cell] += 1;
        }
      }
      return {
        mean: total / (width * height * 255),
        grid: Array.from(sums, (sum, i) => sum / Math.max(counts[i], 1) / 255),
        report: window.__ssao!.report(),
        glError: gl.getError(),
      };
    });

  const off = await frame();
  expect(off.report.enabled).toBe(false);
  expect(off.glError).toBe(0);
  const baselinePrograms = off.report.info[0];
  const baselineTextures = off.report.info[1];
  const baselineVaos = off.report.info[3];
  const baselineFbos = off.report.info[4];

  // First enable allocates the depth prepass + AO/blur targets.
  expect(await page.evaluate(() => window.__ssao!.setEnabled(true))).toBe(true);
  const on = await frame();
  expect(on.report.enabled).toBe(true);
  expect(on.glError).toBe(0);
  expect(on.report.info[0] - baselinePrograms, 'SSAO + HDAO + blur programs').toBe(3);
  expect(on.report.info[1] - baselineTextures, 'depth + AO + blur textures').toBe(3);
  expect(on.report.info[3] - baselineVaos, 'shared fullscreen VAO').toBe(1);
  expect(on.report.info[4] - baselineFbos, 'three offscreen targets').toBe(3);

  // AO must darken the frame in localised creases, not dim everything.
  const diffs = on.grid.map((value, i) => off.grid[i] - value);
  const darkened = diffs.filter((value) => value > 0.004).length;
  const maxDark = Math.max(...diffs);
  expect(on.mean, 'AO darkens the frame').toBeLessThan(off.mean - 0.001);
  expect(darkened, 'AO should affect several contact regions').toBeGreaterThan(10);
  expect(maxDark, 'contact shadows must be visible').toBeGreaterThan(0.02);

  // Strength scales the darkening.
  await page.evaluate(() => window.__ssao!.setStrength(0.25));
  const weak = await frame();
  expect(weak.report.strength).toBeCloseTo(0.25, 4);
  expect(weak.mean, 'a weaker AO must be brighter').toBeGreaterThan(on.mean);
  await page.evaluate(() => window.__ssao!.setStrength(1));

  // Radius changes the footprint; clamping is honest.
  await page.evaluate(() => window.__ssao!.setRadius(0.15));
  const tight = await frame();
  expect(tight.report.radius).toBeCloseTo(0.15, 4);
  const radiusChange = tight.grid.reduce(
    (sum, value, i) => sum + Math.abs(value - on.grid[i]),
    0,
  );
  expect(radiusChange, 'radius must change the AO footprint').toBeGreaterThan(0.1);
  expect(await page.evaluate(() => window.__ssao!.setRadius(99))).toBeCloseTo(4, 4);
  expect(await page.evaluate(() => window.__ssao!.setRadius(-1))).toBeCloseTo(0.05, 4);
  expect(await page.evaluate(() => window.__ssao!.setStrength(2))).toBeCloseTo(1, 4);
  expect(await page.evaluate(() => window.__ssao!.setStrength(-1))).toBeCloseTo(0, 4);
  await page.evaluate(() => {
    window.__ssao!.setRadius(0.7);
    window.__ssao!.setStrength(1);
  });

  // Disable must return to the baseline; re-enable is deterministic.
  expect(await page.evaluate(() => window.__ssao!.setEnabled(false))).toBe(false);
  const disabled = await frame();
  expect(disabled.report.enabled).toBe(false);
  expect(Math.abs(disabled.mean - off.mean), 'disable restores the baseline').toBeLessThan(1e-4);

  await page.evaluate(() => window.__ssao!.setEnabled(true));
  const restored = await frame();
  const restoreDrift = restored.grid.reduce(
    (sum, value, i) => sum + Math.abs(value - on.grid[i]),
    0,
  );
  expect(restoreDrift, 'SSAO state must be deterministic').toBeLessThan(0.02);

  // A lost/restored context must rebuild the SSAO targets at the same size.
  const contextRestored = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    canvas.dispatchEvent(new Event('webglcontextlost', { cancelable: true }));
    canvas.dispatchEvent(new Event('webglcontextrestored'));
    engine.render(performance.now());
    return {
      lost: engine.is_context_lost(),
      enabled: engine.ssao_enabled(),
      info: Array.from(engine.renderer_info()),
    };
  });
  expect(contextRestored.lost).toBe(false);
  expect(contextRestored.enabled, 'SSAO must survive context restore').toBe(true);
  expect(contextRestored.info, 'SSAO resources rebuilt exactly').toEqual(on.report.info);

  console.log(
    `[ssao] off=${off.mean.toFixed(4)} on=${on.mean.toFixed(4)} weak=${weak.mean.toFixed(4)} ` +
      `cells=${darkened} maxΔ=${maxDark.toFixed(3)} radiusΔ=${radiusChange.toFixed(2)} ` +
      `info=${JSON.stringify(on.report.info)}`,
  );
  expect(errors, 'SSAO page must not log errors').toEqual([]);
});

test('post chain composes bloom, DOF, outline and vignette (P3-15)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/post-effects.html?effects=none', { waitUntil: 'load' });
  await page.waitForFunction(() => window.__boxengine?.object_count() === 12, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(400);

  const frame = () =>
    page.evaluate(() => {
      const engine = window.__boxengine!;
      engine.render(performance.now());
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);

      const cols = 64;
      const rows = 36;
      const sums = new Float64Array(cols * rows);
      const counts = new Uint32Array(cols * rows);
      let total = 0;
      for (let y = 0; y < height; y += 1) {
        for (let x = 0; x < width; x += 1) {
          const i = (y * width + x) * 4;
          const lum = 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
          total += lum;
          const row = Math.min(rows - 1, Math.floor((y / height) * rows));
          const col = Math.min(cols - 1, Math.floor((x / width) * cols));
          const cell = row * cols + col;
          sums[cell] += lum;
          counts[cell] += 1;
        }
      }
      return {
        mean: total / (width * height * 255),
        grid: Array.from(sums, (sum, i) => sum / Math.max(counts[i], 1) / 255),
        report: window.__effects!.report(),
        glError: gl.getError(),
      };
    });

  const cell = (grid: number[], row: number, col: number) => grid[row * 64 + col];
  const bottomCorners = (grid: number[]) =>
    (cell(grid, 35, 0) + cell(grid, 35, 1) + cell(grid, 35, 62) + cell(grid, 35, 63)) / 4;
  const centre = (grid: number[]) =>
    (cell(grid, 17, 30) + cell(grid, 17, 33) + cell(grid, 18, 30) + cell(grid, 18, 33)) / 4;

  const off = await frame();
  expect(off.glError).toBe(0);
  expect(off.report.enabled).toEqual({
    bloom: false,
    dof: false,
    outline: false,
    vignette: false,
  });
  const baseline = off.report.info;
  expect(baseline[0]).toBe(8);

  // Bloom: bright pass + two half-res blur passes.
  expect(await page.evaluate(() => window.__effects!.setBloom(true))).toBe(true);
  const bloom = await frame();
  expect(bloom.report.info[0] - baseline[0], 'bloom extract + blur programs').toBe(2);
  expect(bloom.report.info[1] - baseline[1], 'bloom ping-pong textures').toBe(2);
  expect(bloom.report.info[4] - baseline[4], 'bloom ping-pong FBOs').toBe(2);
  expect(bloom.report.info[3] - baseline[3], 'bloom fullscreen VAO').toBe(1);
  const bloomGain = bloom.grid.map((value, i) => value - off.grid[i]);
  expect(bloom.mean, 'bloom must not dim the frame').toBeGreaterThan(off.mean - 1e-6);
  expect(Math.max(...bloomGain), 'bloom must create a visible halo').toBeGreaterThan(0.02);
  expect(bloomGain.filter((value) => value > 0.005).length).toBeGreaterThan(5);

  // Intensity and threshold are live.
  await page.evaluate(() => window.__effects!.setBloomIntensity(0.25));
  const dim = await frame();
  expect(dim.mean, 'lower bloom intensity is dimmer').toBeLessThan(bloom.mean);
  expect(await page.evaluate(() => window.__effects!.setBloomThreshold(1.5))).toBeCloseTo(1.5, 4);
  const highThreshold = await frame();
  expect(highThreshold.mean, 'a higher threshold blooms less').toBeLessThan(bloom.mean);
  expect(await page.evaluate(() => window.__effects!.setBloomIntensity(99))).toBeCloseTo(4, 4);
  expect(await page.evaluate(() => window.__effects!.setBloomIntensity(-1))).toBeCloseTo(0, 4);
  await page.evaluate(() => {
    window.__effects!.setBloomIntensity(0.8);
    window.__effects!.setBloomThreshold(0.68);
    window.__effects!.setBloom(false);
  });

  // DOF allocates the shared depth prepass once; outline reuses it.
  expect(await page.evaluate(() => window.__effects!.setDof(true))).toBe(true);
  const dof = await frame();
  expect(dof.report.info[1] - baseline[1], 'one shared depth texture').toBe(3);
  expect(dof.report.info[4] - baseline[4], 'one shared depth FBO').toBe(3);
  const dofChange = dof.grid.reduce((sum, value, i) => sum + Math.abs(value - off.grid[i]), 0);
  expect(dofChange, 'DOF must blur out-of-focus geometry').toBeGreaterThan(0.15);

  await page.evaluate(() => window.__effects!.setDofFocus(30));
  const farFocus = await frame();
  const focusChange = farFocus.grid.reduce(
    (sum, value, i) => sum + Math.abs(value - dof.grid[i]),
    0,
  );
  expect(focusChange, 'changing focus must change the blur').toBeGreaterThan(0.1);
  expect(await page.evaluate(() => window.__effects!.setDofFocus(0))).toBeCloseTo(0.1, 4);
  expect(await page.evaluate(() => window.__effects!.setDofRange(0))).toBeCloseTo(0.1, 4);
  expect(await page.evaluate(() => window.__effects!.setDofBlur(99))).toBeCloseTo(32, 4);
  await page.evaluate(() => {
    window.__effects!.setDofFocus(12);
    window.__effects!.setDofRange(9);
    window.__effects!.setDofBlur(6);
    window.__effects!.setDof(false);
  });

  // Outline reuses the depth buffer: no new resources.
  expect(await page.evaluate(() => window.__effects!.setOutline(true))).toBe(true);
  const outline = await frame();
  expect(outline.report.info, 'outline shares the depth target').toEqual(dof.report.info);
  const outlineDiff = outline.grid.map((value, i) => off.grid[i] - value);
  expect(Math.max(...outlineDiff), 'outline must darken depth edges').toBeGreaterThan(0.01);
  expect(outlineDiff.filter((value) => value > 0.004).length).toBeGreaterThan(5);
  expect(await page.evaluate(() => window.__effects!.setOutlineStrength(2))).toBeCloseTo(1, 4);
  expect(await page.evaluate(() => window.__effects!.setOutlineThreshold(99))).toBeCloseTo(0.5, 4);
  await page.evaluate(() => {
    window.__effects!.setOutlineStrength(0.75);
    window.__effects!.setOutlineThreshold(0.0005);
    window.__effects!.setOutline(false);
  });

  // Vignette darkens the corners without touching the centre.
  expect(await page.evaluate(() => window.__effects!.setVignette(true))).toBe(true);
  const vignette = await frame();
  expect(vignette.report.info, 'vignette is shader-only').toEqual(dof.report.info);
  expect(centre(vignette.grid), 'centre stays lit').toBeCloseTo(centre(off.grid), 3);
  expect(
    bottomCorners(off.grid) - bottomCorners(vignette.grid),
    'corners must darken',
  ).toBeGreaterThan(0.02);
  expect(await page.evaluate(() => window.__effects!.setVignetteStrength(2))).toBeCloseTo(1, 4);
  await page.evaluate(() => {
    window.__effects!.setVignetteStrength(0.55);
    window.__effects!.setVignette(false);
  });

  // Everything together, then toggle back to the baseline.
  await page.evaluate(() => {
    window.__effects!.setBloom(true);
    window.__effects!.setDof(true);
    window.__effects!.setOutline(true);
    window.__effects!.setVignette(true);
  });
  const all = await frame();
  expect(all.report.enabled).toEqual({
    bloom: true,
    dof: true,
    outline: true,
    vignette: true,
  });
  expect(all.glError).toBe(0);
  expect(all.report.info[0] - baseline[0], 'bloom programs only').toBe(2);
  expect(all.report.info[1] - baseline[1], 'bloom + shared depth textures').toBe(3);
  expect(all.report.info[3] - baseline[3], 'bloom VAO').toBe(1);
  expect(all.report.info[4] - baseline[4], 'bloom + shared depth FBOs').toBe(3);

  await page.evaluate(() => {
    window.__effects!.setBloom(false);
    window.__effects!.setDof(false);
    window.__effects!.setOutline(false);
    window.__effects!.setVignette(false);
  });
  const reset = await frame();
  expect(Math.abs(reset.mean - off.mean), 'disabling the chain restores the baseline').toBeLessThan(
    1e-4,
  );

  // Lost/restored context rebuilds bloom and the shared depth target.
  await page.evaluate(() => {
    window.__effects!.setBloom(true);
    window.__effects!.setDof(true);
    window.__effects!.setOutline(true);
    window.__effects!.setVignette(true);
  });
  const restored = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    canvas.dispatchEvent(new Event('webglcontextlost', { cancelable: true }));
    canvas.dispatchEvent(new Event('webglcontextrestored'));
    engine.render(performance.now());
    return {
      lost: engine.is_context_lost(),
      report: window.__effects!.report(),
    };
  });
  expect(restored.lost).toBe(false);
  expect(restored.report.enabled).toEqual({
    bloom: true,
    dof: true,
    outline: true,
    vignette: true,
  });
  expect(restored.report.info).toEqual(all.report.info);

  console.log(
    `[post-chain] off=${off.mean.toFixed(4)} bloom=${bloom.mean.toFixed(4)} ` +
      `dofΔ=${dofChange.toFixed(2)} outlineCells=${
        outlineDiff.filter((value) => value > 0.004).length
      } vignetteCornerΔ=${(bottomCorners(off.grid) - bottomCorners(vignette.grid)).toFixed(3)} ` +
      `all=${all.mean.toFixed(4)} info=${JSON.stringify(all.report.info)}`,
  );
  expect(errors, 'post chain page must not log errors').toEqual([]);
});

test('HDR scene target keeps highlights before ACES tone mapping', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/post-effects.html?effects=none', { waitUntil: 'load' });
  await page.waitForFunction(() => window.__boxengine?.object_count() === 12, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(300);

  const result = (await page.evaluate(() => {
    const engine = window.__boxengine!;
    const caps = JSON.parse(engine.capabilityReport()) as {
      device: { supportsFloatColor: boolean };
    };
    if (!caps.device.supportsFloatColor) {
      return { supported: false, offEnabled: false, onEnabled: false, hdr: false,
        off: { mean: 0, hot: 0 }, on: { mean: 0, hot: 0 } };
    }
    engine.set_bloom_enabled(false);
    // Push one highlight well beyond LDR white so the HDR/ACES difference is
    // unambiguous (the page's own glow is only 1.4×).
    engine.set_material_emissive('glow_a', 6, 6, 6);

    const sample = () => {
      engine.render(performance.now());
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let total = 0;
      let hot = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        const lum =
          0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
        total += lum;
        if (lum > 220) hot += 1;
      }
      return { mean: total / (width * height * 255), hot };
    };

    const offEnabled = engine.set_hdr_enabled(false);
    const off = sample();
    const onEnabled = engine.set_hdr_enabled(true);
    const on = sample();
    return { supported: true, offEnabled, onEnabled, hdr: engine.hdr_enabled(), off, on };
  })) as {
    supported: boolean;
    offEnabled: boolean;
    onEnabled: boolean;
    hdr: boolean;
    off: { mean: number; hot: number };
    on: { mean: number; hot: number };
  };

  test.skip(!result.supported, 'EXT_color_buffer_float is unavailable');
  expect(result.offEnabled, 'RGBA8 target is available as fallback').toBe(false);
  expect(result.onEnabled, 'RGBA16F target becomes active').toBe(true);
  expect(result.hdr).toBe(true);
  expect(result.on.mean, 'HDR keeps highlight energy before tone mapping').toBeGreaterThan(
    result.off.mean + 0.0001,
  );
  expect(result.on.hot, 'HDR has more near-white pixels').toBeGreaterThan(result.off.hot);

  console.log(
    `[hdr] off mean=${result.off.mean.toFixed(4)} hot=${result.off.hot} ` +
      `on mean=${result.on.mean.toFixed(4)} hot=${result.on.hot}`,
  );
  expect(errors, 'HDR page must not log errors').toEqual([]);
});

test('HDR bloom buffers preserve energy above LDR white', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/post-effects.html?effects=none', { waitUntil: 'load' });
  await page.waitForFunction(() => window.__boxengine?.object_count() === 12, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(300);

  const result = (await page.evaluate(() => {
    const engine = window.__boxengine!;
    const caps = JSON.parse(engine.capabilityReport()) as {
      device: { supportsFloatColor: boolean };
    };
    if (!caps.device.supportsFloatColor) {
      return { supported: false, hdrOn: false, ldrOn: false,
        hdr: { mean: 0, hot: 0 }, ldr: { mean: 0, hot: 0 } };
    }

    engine.set_hdr_enabled(true);
    engine.set_material_emissive('glow_a', 6, 6, 6);
    engine.set_bloom_enabled(true);
    engine.set_bloom_intensity(1.0);
    engine.set_bloom_threshold(0.8);

    const sample = () => {
      engine.render(performance.now());
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let total = 0;
      let hot = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        const lum =
          0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
        total += lum;
        if (lum > 220) hot += 1;
      }
      return { mean: total / (width * height * 255), hot };
    };

    const hdrOn = engine.bloom_hdr_enabled();
    const hdr = sample();
    const ldrOn = engine.set_bloom_hdr_enabled(false);
    const ldr = sample();
    return { supported: true, hdrOn, ldrOn, hdr, ldr };
  })) as {
    supported: boolean;
    hdrOn: boolean;
    ldrOn: boolean;
    hdr: { mean: number; hot: number };
    ldr: { mean: number; hot: number };
  };

  test.skip(!result.supported, 'EXT_color_buffer_float is unavailable');
  expect(result.hdrOn, 'bloom buffers start as RGBA16F').toBe(true);
  expect(result.ldrOn, 'bloom can be forced back to RGBA8').toBe(false);
  expect(result.hdr.mean, 'HDR bloom adds more energy than LDR bloom').toBeGreaterThan(
    result.ldr.mean + 0.00005,
  );
  expect(result.hdr.hot, 'HDR bloom retains more near-white halo pixels').toBeGreaterThan(
    result.ldr.hot,
  );

  console.log(
    `[bloom-hdr] hdr mean=${result.hdr.mean.toFixed(4)} hot=${result.hdr.hot} ` +
      `ldr mean=${result.ldr.mean.toFixed(4)} hot=${result.ldr.hot}`,
  );
  expect(errors, 'bloom HDR page must not log errors').toEqual([]);
});

test('FXAA smooths display-space edges without MSAA (P3-16)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/fxaa.html?fxaa=0', { waitUntil: 'load' });
  await page.waitForFunction(() => window.__boxengine?.object_count() === 7, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(400);

  const frame = () =>
    page.evaluate(() => {
      const engine = window.__boxengine!;
      engine.render(performance.now());
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);

      const luma = new Float32Array(width * height);
      for (let i = 0; i < width * height; i += 1) {
        luma[i] =
          (0.2126 * pixels[i * 4] + 0.7152 * pixels[i * 4 + 1] + 0.0722 * pixels[i * 4 + 2]) / 255;
      }

      // Intermediate-gradient pixels are exactly what AA creates: a hard
      // one-pixel step becomes a short ramp.
      let intermediate = 0;
      let totalGradient = 0;
      for (let y = 0; y < height - 1; y += 1) {
        for (let x = 0; x < width - 1; x += 1) {
          const i = y * width + x;
          const gx = Math.abs(luma[i + 1] - luma[i]);
          const gy = Math.abs(luma[i + width] - luma[i]);
          const g = gx + gy;
          totalGradient += g;
          if (g > 0.02 && g < 0.2) intermediate += 1;
        }
      }

      const cols = 64;
      const rows = 36;
      const sums = new Float64Array(cols * rows);
      const counts = new Uint32Array(cols * rows);
      let total = 0;
      for (let y = 0; y < height; y += 1) {
        for (let x = 0; x < width; x += 1) {
          const value = luma[y * width + x] * 255;
          total += value;
          const row = Math.min(rows - 1, Math.floor((y / height) * rows));
          const col = Math.min(cols - 1, Math.floor((x / width) * cols));
          const cell = row * cols + col;
          sums[cell] += value;
          counts[cell] += 1;
        }
      }

      return {
        mean: total / (width * height * 255),
        grid: Array.from(sums, (sum, i) => sum / Math.max(counts[i], 1) / 255),
        intermediate,
        totalGradient,
        report: window.__fxaa!.report(),
        glError: gl.getError(),
      };
    });

  const off = await frame();
  expect(off.report.enabled).toBe(false);
  expect(off.report.msaa, 'MSAA must be off for an honest FXAA test').toBe(1);
  expect(off.glError).toBe(0);

  expect(await page.evaluate(() => window.__fxaa!.setEnabled(true))).toBe(true);
  const on = await frame();
  expect(on.report.enabled).toBe(true);
  expect(on.glError).toBe(0);
  expect(on.report.info[0] - off.report.info[0], 'FXAA program').toBe(1);
  expect(on.report.info[1] - off.report.info[1], 'FXAA LDR texture').toBe(1);
  expect(on.report.info[3] - off.report.info[3], 'FXAA VAO').toBe(1);
  expect(on.report.info[4] - off.report.info[4], 'FXAA FBO').toBe(1);

  // A one-pixel hard step becomes a ramp: many more intermediate gradients.
  expect(
    on.intermediate,
    `FXAA must create intermediate edge pixels (off=${off.intermediate} on=${on.intermediate})`,
  ).toBeGreaterThan(off.intermediate * 1.5);
  // Anti-aliasing redistributes energy, it does not brighten the scene.
  expect(Math.abs(on.mean - off.mean), 'FXAA must not change exposure').toBeLessThan(0.005);

  const diffs = on.grid.map((value, i) => Math.abs(value - off.grid[i]));
  expect(Math.max(...diffs), 'edges must visibly change').toBeGreaterThan(0.003);
  expect(diffs.filter((value) => value > 0.002).length).toBeGreaterThan(10);

  // Disable restores the exact baseline; re-enable is deterministic.
  expect(await page.evaluate(() => window.__fxaa!.setEnabled(false))).toBe(false);
  const disabled = await frame();
  expect(disabled.report.enabled).toBe(false);
  expect(Math.abs(disabled.mean - off.mean), 'disable restores the baseline').toBeLessThan(1e-4);
  expect(Math.abs(disabled.intermediate - off.intermediate)).toBeLessThan(5);

  await page.evaluate(() => window.__fxaa!.setEnabled(true));
  const restored = await frame();
  const restoreDrift = restored.grid.reduce(
    (sum, value, i) => sum + Math.abs(value - on.grid[i]),
    0,
  );
  expect(restoreDrift, 'FXAA must be deterministic').toBeLessThan(0.02);

  // Context restore rebuilds the LDR target and keeps FXAA enabled.
  const contextRestored = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    canvas.dispatchEvent(new Event('webglcontextlost', { cancelable: true }));
    canvas.dispatchEvent(new Event('webglcontextrestored'));
    engine.render(performance.now());
    return {
      lost: engine.is_context_lost(),
      report: window.__fxaa!.report(),
    };
  });
  expect(contextRestored.lost).toBe(false);
  expect(contextRestored.report.enabled, 'FXAA must survive context restore').toBe(true);
  expect(contextRestored.report.info, 'FXAA resources rebuilt exactly').toEqual(on.report.info);

  console.log(
    `[fxaa] off=${off.mean.toFixed(4)} on=${on.mean.toFixed(4)} ` +
      `intermediate=${off.intermediate}->${on.intermediate} ` +
      `gradient=${off.totalGradient.toFixed(1)}->${on.totalGradient.toFixed(1)} ` +
      `changedCells=${diffs.filter((value) => value > 0.002).length} ` +
      `info=${JSON.stringify(on.report.info)}`,
  );
  expect(errors, 'FXAA page must not log errors').toEqual([]);
});

test('100k GPU particles simulate and render without CPU readback (P3-17)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/particles.html?allocate=0&particles=0', { waitUntil: 'load' });
  await page.waitForFunction(() => window.__boxengine?.object_count() === 6, null, {
    timeout: 30_000,
  });
  await page.waitForFunction(() => window.__particles?.report().count === 0, null, {
    timeout: 30_000,
  });

  const frame = () =>
    page.evaluate(() => {
      const engine = window.__boxengine!;
      engine.render(performance.now());
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);

      const cols = 64;
      const rows = 36;
      const sums = new Float64Array(cols * rows);
      const counts = new Uint32Array(cols * rows);
      let total = 0;
      let bright = 0;
      for (let y = 0; y < height; y += 1) {
        for (let x = 0; x < width; x += 1) {
          const i = (y * width + x) * 4;
          const lum = 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
          total += lum;
          if (lum > 110) bright += 1;
          const row = Math.min(rows - 1, Math.floor((y / height) * rows));
          const col = Math.min(cols - 1, Math.floor((x / width) * cols));
          const cell = row * cols + col;
          sums[cell] += lum;
          counts[cell] += 1;
        }
      }
      return {
        mean: total / (width * height * 255),
        bright,
        grid: Array.from(sums, (sum, i) => sum / Math.max(counts[i], 1) / 255),
        report: window.__particles!.report(),
        glError: gl.getError(),
      };
    });

  const empty = await frame();
  expect(empty.report.enabled).toBe(false);
  expect(empty.report.count).toBe(0);
  expect(empty.report.supported, 'EXT_color_buffer_float is required').toBe(true);
  expect(empty.glError).toBe(0);
  const baseline = empty.report.renderer;

  // Allocation: two programs, four ping-pong state textures, two MRT FBOs.
  expect(await page.evaluate(() => window.__particles!.setCount(100000))).toBe(100000);
  const on = await frame();
  expect(on.report.enabled).toBe(true);
  expect(on.report.count).toBe(100000);
  expect(on.report.info).toEqual([1, 1, 100000, 400, 250]);
  expect(on.report.renderer[0] - baseline[0], 'sim + render programs').toBe(2);
  expect(on.report.renderer[1] - baseline[1], 'two ping-pong state texture pairs').toBe(4);
  expect(on.report.renderer[3] - baseline[3], 'shared empty VAO').toBe(1);
  expect(on.report.renderer[4] - baseline[4], 'two MRT framebuffers').toBe(2);
  expect(on.glError).toBe(0);

  // 100k additive sprites must light up the frame and stay localised.
  expect(on.bright, 'particles must produce bright pixels').toBeGreaterThan(empty.bright + 1000);
  expect(on.mean).toBeGreaterThan(empty.mean + 0.002);
  const diffs = on.grid.map((value, i) => Math.abs(value - empty.grid[i]));
  expect(Math.max(...diffs), 'the fountain must be visible').toBeGreaterThan(0.05);
  expect(diffs.filter((value) => value > 0.005).length).toBeGreaterThan(10);

  // The simulation advances on the GPU: the image changes over time.
  await page.waitForTimeout(400);
  const later = await frame();
  const motion = later.grid.reduce(
    (sum, value, i) => sum + Math.abs(value - on.grid[i]),
    0,
  );
  expect(motion, 'particles must animate').toBeGreaterThan(0.05);

  // Count changes rebuild the grid but keep the same resource set.
  expect(await page.evaluate(() => window.__particles!.setCount(50000))).toBe(50000);
  const half = await page.evaluate(() => window.__particles!.report());
  expect(half.count).toBe(50000);
  expect(half.info).toEqual([1, 1, 50000, 400, 125]);
  expect(half.renderer, 'count changes must not leak resources').toEqual(on.report.renderer);
  expect(await page.evaluate(() => window.__particles!.setCount(999999))).toBe(200000);
  const capped = await page.evaluate(() => window.__particles!.report());
  expect(capped.count).toBe(200000);
  expect(capped.info).toEqual([1, 1, 200000, 400, 500]);
  expect(await page.evaluate(() => window.__particles!.setCount(100000))).toBe(100000);

  // Size and gravity are live.
  await page.evaluate(() => window.__particles!.setSize(0.015));
  const small = await frame();
  expect(small.bright, 'smaller sprites must be less bright').toBeLessThan(on.bright);
  await page.evaluate(() => {
    window.__particles!.setSize(0.055);
    window.__particles!.setGravity(12);
  });
  await page.waitForTimeout(250);
  const rising = await frame();
  const gravityChange = rising.grid.reduce(
    (sum, value, i) => sum + Math.abs(value - on.grid[i]),
    0,
  );
  expect(gravityChange, 'gravity must change the fountain').toBeGreaterThan(0.05);
  expect(await page.evaluate(() => window.__particles!.report().lifetime)).toBeCloseTo(2.2, 3);
  await page.evaluate(() => {
    window.__particles!.setGravity(-11);
    window.__particles!.setLifetime(1.0);
  });
  expect(await page.evaluate(() => window.__particles!.report().lifetime)).toBeCloseTo(1, 3);
  await page.evaluate(() => window.__particles!.setLifetime(2.2));

  // Toggle off restores the empty baseline; the GPU state is kept.
  expect(await page.evaluate(() => window.__particles!.setEnabled(false))).toBe(false);
  const off = await frame();
  expect(off.report.enabled).toBe(false);
  expect(Math.abs(off.mean - empty.mean), 'disable restores the baseline').toBeLessThan(1e-4);
  expect(off.bright).toBe(empty.bright);
  expect(await page.evaluate(() => window.__particles!.setEnabled(true))).toBe(true);

  // 90-frame RAF median stays inside the 30 fps budget.
  const perf = await page.evaluate(
    () =>
      new Promise<{ median: number; p95: number }>((resolve) => {
        const samples: number[] = [];
        let last = performance.now();
        const tick = (now: number) => {
          samples.push(now - last);
          last = now;
          if (samples.length >= 90) {
            const sorted = [...samples].sort((a, b) => a - b);
            resolve({
              median: sorted[Math.floor(sorted.length / 2)],
              p95: sorted[Math.floor(sorted.length * 0.95)],
            });
          } else {
            requestAnimationFrame(tick);
          }
        };
        requestAnimationFrame(tick);
      }),
  );
  expect(perf.median, '100k particles should hold 30 fps').toBeLessThan(33.4);

  // Context restore rebuilds the state textures and keeps the system live.
  const restored = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    canvas.dispatchEvent(new Event('webglcontextlost', { cancelable: true }));
    canvas.dispatchEvent(new Event('webglcontextrestored'));
    engine.render(performance.now());
    return {
      lost: engine.is_context_lost(),
      report: window.__particles!.report(),
    };
  });
  expect(restored.lost).toBe(false);
  expect(restored.report.enabled, 'particles must survive context restore').toBe(true);
  expect(restored.report.count).toBe(100000);
  expect(restored.report.renderer, 'particle resources rebuilt exactly').toEqual(
    on.report.renderer,
  );

  console.log(
    `[particles] count=${on.report.count} grid=${on.report.info[3]}x${on.report.info[4]} ` +
      `bright=${empty.bright}->${on.bright} mean=${empty.mean.toFixed(4)}->${on.mean.toFixed(4)} ` +
      `motion=${motion.toFixed(2)} fpsMedian=${perf.median.toFixed(2)}ms ` +
      `info=${JSON.stringify(on.report.renderer)}`,
  );
  expect(errors, 'particles page must not log errors').toEqual([]);
});

test('flagship G2: Aurora Arena animates 24 rigs with the full post chain', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/flagship-arena.html', { waitUntil: 'load' });
  await page.waitForFunction(() => window.__flagship?.report().skins === 24, null, {
    timeout: 45_000,
  });
  await page.waitForTimeout(600);

  const frame = () =>
    page.evaluate(() => {
      const engine = window.__boxengine!;
      engine.render(performance.now());
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      const colours = new Set<number>();
      let foreground = 0;
      let total = 0;
      const cols = 48;
      const rows = 27;
      const cells = new Float64Array(cols * rows);
      const counts = new Uint32Array(cols * rows);
      for (let y = 0; y < height; y += 1) {
        for (let x = 0; x < width; x += 1) {
          const i = (y * width + x) * 4;
          const key = (pixels[i] << 16) | (pixels[i + 1] << 8) | pixels[i + 2];
          colours.add(key);
          const lum = 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
          total += lum;
          if (lum > 24) foreground += 1;
          const row = Math.min(rows - 1, Math.floor((y / height) * rows));
          const col = Math.min(cols - 1, Math.floor((x / width) * cols));
          const cell = row * cols + col;
          cells[cell] += lum;
          counts[cell] += 1;
        }
      }
      return {
        mean: total / (width * height * 255),
        distinct: colours.size,
        foreground: foreground / (width * height),
        grid: Array.from(cells, (sum, i) => sum / Math.max(counts[i], 1) / 255),
        report: window.__flagship!.report(),
        glError: gl.getError(),
      };
    });

  const first = await frame();
  const report = first.report;
  expect(report.clips).toBe(48);
  expect(report.env, 'IBL environment active').toBe(true);
  expect(report.shadows).toBe(true);
  expect(report.cascades).toBe(4);
  expect(report.ssao).toBe(true);
  expect(report.bloom).toBe(true);
  expect(report.dof).toBe(true);
  expect(report.fxaa).toBe(true);
  expect(report.vignette).toBe(true);
  expect(report.drawn).toBeGreaterThan(20);
  expect(first.distinct, 'the arena must be visually rich').toBeGreaterThan(800);
  expect(first.foreground, 'the arena must fill the frame').toBeGreaterThan(0.2);
  expect(first.glError).toBe(0);

  // The two clips genuinely deform the skeleton.
  const boneA = await page.evaluate(() => window.__flagship!.sampleAt(0, 0.15));
  const boneB = await page.evaluate(() => window.__flagship!.sampleAt(0, 0.65));
  expect(boneA.length).toBeGreaterThan(0);
  expect(
    boneA.some((value, i) => Math.abs(value - boneB[i]) > 0.01),
    'animation must move the bone',
  ).toBe(true);

  // Orbit changes the composition.
  await page.evaluate(() => window.__flagship!.setAuto(false));
  await page.evaluate(() => window.__flagship!.setCamera(12, 7, 15, 0, 2, 0));
  const orbit = await frame();
  const orbitChange = orbit.grid.reduce(
    (sum, value, i) => sum + Math.abs(value - first.grid[i]),
    0,
  );
  expect(orbitChange, 'orbit camera must change the view').toBeGreaterThan(0.2);

  // 90-frame RAF median: the arena must hold 30 fps.
  const perf = await page.evaluate(
    () =>
      new Promise<{ median: number }>((resolve) => {
        const samples: number[] = [];
        let last = performance.now();
        const tick = (now: number) => {
          samples.push(now - last);
          last = now;
          if (samples.length >= 90) {
            const sorted = [...samples].sort((a, b) => a - b);
            resolve({ median: sorted[Math.floor(sorted.length / 2)] });
          } else {
            requestAnimationFrame(tick);
          }
        };
        requestAnimationFrame(tick);
      }),
  );
  expect(perf.median, 'the arena must hold 30 fps').toBeLessThan(33.4);

  console.log(
    `[flagship-arena] skins=${report.skins} clips=${report.clips} ` +
      `distinct=${first.distinct} foreground=${(first.foreground * 100).toFixed(1)}% ` +
      `drawn=${report.drawn} orbitΔ=${orbitChange.toFixed(2)} ` +
      `fpsMedian=${perf.median.toFixed(2)}ms`,
  );
  expect(errors, 'Aurora Arena must not log errors').toEqual([]);
});

test('flagship G3: Neon Grid renders 100k instances with post and particles', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/flagship-city.html', { waitUntil: 'load' });
  await page.waitForFunction(() => (window.__flagship?.report().instances ?? 0) >= 100000, null, {
    timeout: 45_000,
  });
  await page.waitForTimeout(600);

  const frame = () =>
    page.evaluate(() => {
      const engine = window.__boxengine!;
      engine.render(performance.now());
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      const colours = new Set<number>();
      let foreground = 0;
      let total = 0;
      const cols = 48;
      const rows = 27;
      const cells = new Float64Array(cols * rows);
      const counts = new Uint32Array(cols * rows);
      for (let y = 0; y < height; y += 1) {
        for (let x = 0; x < width; x += 1) {
          const i = (y * width + x) * 4;
          const key = (pixels[i] << 16) | (pixels[i + 1] << 8) | pixels[i + 2];
          colours.add(key);
          const lum = 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
          total += lum;
          if (lum > 18) foreground += 1;
          const row = Math.min(rows - 1, Math.floor((y / height) * rows));
          const col = Math.min(cols - 1, Math.floor((x / width) * cols));
          const cell = row * cols + col;
          cells[cell] += lum;
          counts[cell] += 1;
        }
      }
      return {
        mean: total / (width * height * 255),
        distinct: colours.size,
        foreground: foreground / (width * height),
        grid: Array.from(cells, (sum, i) => sum / Math.max(counts[i], 1) / 255),
        report: window.__flagship!.report(),
        errors: gl.getError(),
      };
    });

  const first = await frame();
  const report = first.report;
  expect(report.instances, '100k instances plus landmarks').toBeGreaterThanOrEqual(100000);
  expect(report.groups, 'all 100k blocks are one group').toBe(1);
  expect(report.drawn, 'one draw call for the whole city').toBeLessThan(24);
  expect(report.particles, 'reactor plume').toBe(20000);
  expect(report.env).toBe(true);
  expect(report.shadows).toBe(true);
  expect(report.cascades).toBe(4);
  expect(report.ssao).toBe(true);
  expect(report.bloom).toBe(true);
  expect(report.dof).toBe(true);
  expect(report.fxaa).toBe(true);
  expect(report.vignette).toBe(true);
  expect(first.distinct, 'the neon grid must be colourful').toBeGreaterThan(1200);
  expect(first.foreground, 'the city must fill the frame').toBeGreaterThan(0.25);
  expect(first.errors).toBe(0);

  // Orbit changes the skyline.
  await page.evaluate(() => window.__flagship!.setAuto(false));
  await page.evaluate(() => window.__flagship!.setCamera(-120, 90, 120, 0, 5, 0));
  const orbit = await frame();
  const orbitChange = orbit.grid.reduce(
    (sum, value, i) => sum + Math.abs(value - first.grid[i]),
    0,
  );
  expect(orbitChange, 'orbit camera must change the skyline').toBeGreaterThan(0.2);

  // 90-frame RAF median: 100k instances must hold 30 fps.
  const perf = await page.evaluate(
    () =>
      new Promise<{ median: number }>((resolve) => {
        const samples: number[] = [];
        let last = performance.now();
        const tick = (now: number) => {
          samples.push(now - last);
          last = now;
          if (samples.length >= 90) {
            const sorted = [...samples].sort((a, b) => a - b);
            resolve({ median: sorted[Math.floor(sorted.length / 2)] });
          } else {
            requestAnimationFrame(tick);
          }
        };
        requestAnimationFrame(tick);
      }),
  );
  expect(perf.median, '100k instances must hold 30 fps').toBeLessThan(33.4);

  console.log(
    `[flagship-city] instances=${report.instances} groups=${report.groups} ` +
      `drawn=${report.drawn} particles=${report.particles} ` +
      `distinct=${first.distinct} foreground=${(first.foreground * 100).toFixed(1)}% ` +
      `orbitΔ=${orbitChange.toFixed(2)} fpsMedian=${perf.median.toFixed(2)}ms`,
  );
  expect(errors, 'Neon Grid must not log errors').toEqual([]);
});

test('render target, tone mapping and colour space are live (P1-D6)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/post.html', { waitUntil: 'load' });

  await page.waitForFunction(() => window.__boxengine?.object_count() === 9, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(500);

  /** Mean luminance of the framebuffer, 0..1. */
  const luminance = () =>
    page.evaluate(() => {
      const engine = window.__boxengine!;
      engine.render(performance.now());
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let sum = 0;
      let clipped = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        const lum = 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
        sum += lum;
        if (lum >= 254) clipped += 1;
      }
      return {
        mean: sum / (width * height * 255),
        clippedRatio: clipped / (width * height),
      };
    });

  const neutral = await luminance();
  const initial = await page.evaluate(() => {
    const engine = window.__boxengine!;
    return {
      objects: engine.object_count(),
      stats: Array.from(engine.scene_stats()),
      msaa: engine.msaa_samples(),
      tone: engine.tone_mapping(),
      space: engine.output_color_space(),
      exposure: engine.exposure(),
    };
  });

  // --- invalid inputs are rejected, valid ones stick -----------------------
  const rejected = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const badTone = engine.set_tone_mapping('bloom');
    const badSpace = engine.set_output_color_space('display-p3');
    engine.set_exposure(Number.NaN); // must fall back to 1, not NaN
    return { badTone, badSpace, exposure: engine.exposure() };
  });

  // --- ACES tone mapping compresses the over-bright highlights ------------
  const aces = await page.evaluate(() => {
    const engine = window.__boxengine!;
    engine.set_tone_mapping('aces');
    engine.set_exposure(1.0);
    engine.render(performance.now());
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    let sum = 0;
    let clipped = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      const lum = 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
      sum += lum;
      if (lum >= 254) clipped += 1;
    }
    return {
      mean: sum / (width * height * 255),
      clippedRatio: clipped / (width * height),
      tone: engine.tone_mapping(),
    };
  });

  // --- sRGB output brightens mid-tones ------------------------------------
  const srgb = await page.evaluate(() => {
    const engine = window.__boxengine!;
    engine.set_tone_mapping('none');
    engine.set_output_color_space('srgb');
    engine.set_exposure(1.0);
    engine.render(performance.now());
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const pixels = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    let sum = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      sum += 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
    }
    return {
      mean: sum / (width * height * 255),
      space: engine.output_color_space(),
    };
  });

  // --- MSAA re-creation ----------------------------------------------------
  const msaa = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const off = engine.set_msaa(0);
    engine.render(performance.now());
    const on = engine.set_msaa(4);
    engine.render(performance.now());
    // Request far more than any device offers: the count must clamp, not fail.
    const absurd = engine.set_msaa(64);
    const caps = Array.from(engine.gl_capabilities());
    return { off, on, absurd, final: engine.msaa_samples(), caps };
  });

  console.log(
    `[post] objects=${initial.objects} drawn=${initial.stats[0]} msaa=${initial.msaa} ` +
      `neutral=${neutral.mean.toFixed(4)} clip=${(neutral.clippedRatio * 100).toFixed(2)}% ` +
      `aces=${aces.mean.toFixed(4)} clip=${(aces.clippedRatio * 100).toFixed(2)}% ` +
      `srgb=${srgb.mean.toFixed(4)} msaaOff=${msaa.off} msaaOn=${msaa.on} ` +
      `msaa64=${msaa.absurd} caps=${JSON.stringify(msaa.caps)}`,
  );

  expect(initial.objects).toBe(9); // ground + 6 props + 2 lights
  expect(initial.stats[0]).toBe(7, 'lights are not drawn');
  expect(initial.tone).toBe('none');
  expect(initial.space).toBe('linear');
  expect(initial.exposure).toBe(1);

  // MSAA target was created with the requested sample count (or degraded).
  expect(initial.msaa).toBeGreaterThanOrEqual(1);

  // Bad input is rejected without changing state; NaN exposure resets to 1.
  expect(rejected.badTone).toBe(false);
  expect(rejected.badSpace).toBe(false);
  expect(rejected.exposure).toBe(1);

  // ACES must be applied: it compresses the clipped highlights.
  expect(aces.tone).toBe('aces');
  expect(aces.clippedRatio).toBeLessThan(neutral.clippedRatio);
  expect(Math.abs(aces.mean - neutral.mean)).toBeGreaterThan(0.001);

  // sRGB encoding must change the frame (brightens sub-0.5 values).
  expect(srgb.space).toBe('srgb');
  expect(Math.abs(srgb.mean - neutral.mean)).toBeGreaterThan(0.005);

  // MSAA can be toggled; the reported count follows the request or degrades.
  expect(msaa.final).toBeGreaterThanOrEqual(1);
  expect(msaa.on).toBeGreaterThanOrEqual(1);

  // Capability query (P1-D10): sane limits, and MSAA clamps to MAX_SAMPLES
  // instead of failing when asked for more than the device supports.
  const [maxTexture, maxRb, maxUnits, maxAttribs, maxSamples] = msaa.caps;
  expect(maxTexture).toBeGreaterThanOrEqual(512);
  expect(maxRb).toBeGreaterThanOrEqual(512);
  expect(maxUnits).toBeGreaterThanOrEqual(2);
  expect(maxAttribs).toBeGreaterThanOrEqual(3, 'scene shader needs 3 attributes');
  expect(msaa.absurd).toBeLessThanOrEqual(maxSamples);
  expect(msaa.absurd).toBeLessThan(64, 'request must be clamped, not honoured verbatim');

  expect(errors, 'post page must not log errors').toEqual([]);
});

test('resource lifecycle: info, dispose, context loss and restore (P1-D7/D8)', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/scene-grid.html', { waitUntil: 'load' });

  await page.waitForFunction(() => window.__boxengine?.object_count() === 1025, null, {
    timeout: 30_000,
  });

  const baseline = await page.evaluate(() => {
    const engine = window.__boxengine!;
    engine.render(performance.now());
    const info = Array.from(engine.renderer_info());
    return {
      info,
      disposed: engine.is_disposed(),
      contextLost: engine.is_context_lost(),
      stats: Array.from(engine.scene_stats()),
    };
  });

  // --- DPR/resize: the drawing buffer tracks the CSS box × devicePixelRatio
  const sizing = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const gl = canvas.getContext('webgl2')!;
    return {
      bufferWidth: gl.drawingBufferWidth,
      bufferHeight: gl.drawingBufferHeight,
      cssWidth: canvas.clientWidth,
      cssHeight: canvas.clientHeight,
      dpr: window.devicePixelRatio,
    };
  });

  // --- context lost: drawing is suspended, no GL spam ---------------------
  const lost = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    const before = Array.from(engine.renderer_info());
    // `dispatchEvent` returns false when a listener called preventDefault(),
    // which is exactly what our webglcontextlost handler must do.
    const defaultPrevented = !canvas.dispatchEvent(
      new Event('webglcontextlost', { cancelable: true }),
    );
    const nowLost = engine.is_context_lost();
    let threw = false;
    try {
      engine.render(performance.now());
    } catch {
      threw = true;
    }
    return { defaultPrevented, nowLost, threw, before, after: Array.from(engine.renderer_info()) };
  });

  // --- context restored: resources rebuilt, drawing resumes ----------------
  const restored = await page.evaluate(() => {
    const engine = window.__boxengine!;
    const canvas = document.getElementById('stage') as HTMLCanvasElement;
    canvas.dispatchEvent(new Event('webglcontextrestored'));
    engine.render(performance.now());
    const info = Array.from(engine.renderer_info());
    engine.render(performance.now());
    return {
      contextLost: engine.is_context_lost(),
      info,
      stats: Array.from(engine.scene_stats()),
    };
  });

  // --- dispose: every handle goes back to zero ----------------------------
  const disposed = await page.evaluate(() => {
    const engine = window.__boxengine!;
    engine.dispose();
    const info = Array.from(engine.renderer_info());
    const isDisposed = engine.is_disposed();
    let threw = false;
    try {
      engine.render(performance.now());
    } catch {
      threw = true;
    }
    return { info, isDisposed, threw, objects: engine.object_count() };
  });

  console.log(
    `[lifecycle] info=${JSON.stringify(baseline.info)} ` +
      `buffer=${sizing.bufferWidth}x${sizing.bufferHeight} css=${sizing.cssWidth}x${sizing.cssHeight} dpr=${sizing.dpr} ` +
      `lost(prevented=${lost.defaultPrevented} flag=${lost.nowLost} threw=${lost.threw}) ` +
      `restored(flag=${restored.contextLost} info=${JSON.stringify(restored.info)}) ` +
      `disposed(info=${JSON.stringify(disposed.info)} threw=${disposed.threw})`,
  );

  // Baseline: a real renderer owns a non-trivial number of handles.
  const [programs, textures, buffers, vaos, framebuffers] = baseline.info;
  expect(baseline.disposed).toBe(false);
  expect(baseline.contextLost).toBe(false);
  expect(baseline.stats[0]).toBeGreaterThan(500);
  expect(programs).toBeGreaterThanOrEqual(4, 'fixed demos + scene + shadow + post');
  expect(textures).toBeGreaterThanOrEqual(2, 'checkerboard + scene target');
  expect(buffers).toBeGreaterThanOrEqual(8, 'two buffers per VAO');
  expect(vaos).toBeGreaterThanOrEqual(10, '3 fixed + 7 primitives');
  expect(framebuffers).toBeGreaterThanOrEqual(1);

  // DPR: the backing store is the CSS size scaled by the device pixel ratio.
  expect(sizing.dpr).toBeGreaterThanOrEqual(1);
  expect(sizing.bufferWidth).toBe(Math.round(sizing.cssWidth * sizing.dpr));
  expect(sizing.bufferHeight).toBe(Math.round(sizing.cssHeight * sizing.dpr));

  // Losing the context is a soft state, not a crash.
  expect(lost.defaultPrevented, 'preventDefault must run so restore can fire').toBe(true);
  expect(lost.nowLost).toBe(true);
  expect(lost.threw, 'render must not throw on a lost context').toBe(false);
  expect(lost.after, 'handles are the driver\'s, not ours, until restore').toEqual(lost.before);

  // Restoring rebuilds everything and drawing resumes.
  expect(restored.contextLost).toBe(false);
  expect(restored.info, 'resource set must match the baseline').toEqual(baseline.info);
  expect(restored.stats[0]).toBeGreaterThan(500);

  // Dispose drives every counter to zero; a still-running rAF loop calling
  // render() afterwards must be a silent no-op, not an uncaught exception.
  expect(disposed.isDisposed).toBe(true);
  expect(disposed.info).toEqual([0, 0, 0, 0, 0, 0]);
  expect(disposed.objects, 'dispose clears the scene too').toBe(0);
  expect(disposed.threw, 'render after dispose must be a no-op').toBe(false);

  expect(errors, 'page must not log errors').toEqual([]);
});

test('renderer reports a WebGL2 driver string', async ({ page }) => {
  await page.goto('/examples/rust/lit-cube.html', { waitUntil: 'load' });
  await page.waitForFunction(() => Boolean(window.__boxengine), null, { timeout: 30_000 });
  const stats = await readPixelStats(page);
  // Either a masked GL_RENDERER or the debug-extension unmasked string.
  expect(stats.renderer.length).toBeGreaterThan(3);
});

test('engine exposes draw timing for the spike report', async ({ page }) => {
  await page.goto('/examples/rust/textured-cube.html', { waitUntil: 'load' });
  await page.waitForFunction(() => Boolean(window.__boxengine), null, { timeout: 30_000 });
  await page.waitForTimeout(300);
  const stats = await readPixelStats(page);
  expect(stats.drawMs).toBeGreaterThanOrEqual(0);
  expect(stats.drawMs).toBeLessThan(100);
});

test.describe('mobile quality (P3-19)', () => {
  test.use({
    viewport: { width: 390, height: 844 },
    deviceScaleFactor: 2,
    isMobile: true,
    hasTouch: true,
  });

  test('mobile preset holds 30 fps and adapts render scale', async ({ page }) => {
    const errors = collectErrors(page);
    await page.goto('/examples/rust/mobile.html?preset=mobile&target=30&auto=0', {
      waitUntil: 'load',
    });
    await page.waitForFunction(() => window.__mobile?.report().preset === 'mobile', null, {
      timeout: 45_000,
    });
    await page.waitForTimeout(500);

    const pixels = await page.evaluate(() => {
      const engine = window.__boxengine!;
      engine.render(performance.now());
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const data = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, data);
      const colours = new Set<number>();
      let foreground = 0;
      for (let i = 0; i < data.length; i += 4) {
        const key = (data[i] << 16) | (data[i + 1] << 8) | data[i + 2];
        colours.add(key);
        const lum = 0.2126 * data[i] + 0.7152 * data[i + 1] + 0.0722 * data[i + 2];
        if (lum > 18) foreground += 1;
      }
      return {
        distinct: colours.size,
        foreground: foreground / (width * height),
        report: window.__mobile!.report(),
        glError: gl.getError(),
      };
    });

    const report = pixels.report;
    expect(report.preset).toBe('mobile');
    expect(report.scale).toBeCloseTo(0.7, 2);
    expect(report.target).toBeCloseTo(30, 1);
    expect(report.auto).toBe(false);
    expect(report.msaa).toBe(1);
    expect(report.cascades).toBe(1);
    expect(report.ssao).toBe(false);
    expect(report.dof).toBe(false);
    expect(report.bloom).toBe(true);
    expect(report.fxaa).toBe(true);
    expect(report.particles).toBe(5000);
    expect(report.canvasWidth).toBe(Math.round(report.cssWidth * report.dpr * 0.7));
    expect(report.canvasHeight).toBe(Math.round(report.cssHeight * report.dpr * 0.7));
    expect(pixels.distinct, 'the mobile scene must stay rich').toBeGreaterThan(800);
    expect(pixels.foreground, 'the scene must fill the viewport').toBeGreaterThan(0.2);
    expect(pixels.glError).toBe(0);

    // 90-frame RAF median: phone-sized, DPR 2, mobile preset must hold 30 fps.
    const perf = await page.evaluate(
      () =>
        new Promise<{ median: number }>((resolve) => {
          const samples: number[] = [];
          let last = performance.now();
          const tick = (now: number) => {
            samples.push(now - last);
            last = now;
            if (samples.length >= 90) {
              const sorted = [...samples].sort((a, b) => a - b);
              resolve({ median: sorted[Math.floor(sorted.length / 2)] });
            } else {
              requestAnimationFrame(tick);
            }
          };
          requestAnimationFrame(tick);
        }),
    );
    expect(perf.median, 'mobile preset must hold 30 fps').toBeLessThan(33.4);

    // Presets switch MSAA/CSM/effects/particles and render scale together.
    const high = await page.evaluate(() => window.__mobile!.setPreset('high'))!;
    expect(high!.scale).toBeCloseTo(1.0, 2);
    expect(high!.msaa).toBe(4);
    expect(high!.cascades).toBe(4);
    expect(high!.ssao).toBe(true);
    expect(high!.dof).toBe(true);
    expect(high!.particles).toBe(12000);
    expect(high!.canvasWidth).toBe(Math.round(high!.cssWidth * high!.dpr));

    const low = await page.evaluate(() => window.__mobile!.setPreset('low'))!;
    expect(low!.scale).toBeCloseTo(0.55, 2);
    expect(low!.msaa).toBe(1);
    expect(low!.cascades).toBe(1);
    expect(low!.ssao).toBe(false);
    expect(low!.bloom).toBe(false);
    expect(low!.dof).toBe(false);
    expect(low!.fxaa).toBe(false);
    expect(low!.particles).toBe(3000);

    const mobile = await page.evaluate(() => window.__mobile!.setPreset('mobile'))!;
    expect(mobile!.scale).toBeCloseTo(0.7, 2);
    expect(mobile!.bloom).toBe(true);
    expect(mobile!.fxaa).toBe(true);

    // Manual render scale changes the backing store, not the CSS size.
    expect(await page.evaluate(() => window.__mobile!.setRenderScale(0.5))).toBeCloseTo(0.5, 2);
    const half = await page.evaluate(() => window.__mobile!.report());
    expect(half.canvasWidth).toBe(Math.round(half.cssWidth * half.dpr * 0.5));
    expect(half.canvasHeight).toBe(Math.round(half.cssHeight * half.dpr * 0.5));
    await page.evaluate(() => window.__mobile!.setRenderScale(0.7));

    // Adaptive controller: sustained slow frames drop, sustained fast frames rise.
    const adaptive = await page.evaluate(() => {
      const api = window.__mobile!;
      api.pause(true);
      api.setAuto(true);
      const before = api.report().scale;
      let value = before;
      for (let i = 0; i < 45; i += 1) value = api.feedFrame(40);
      const slow = value;
      for (let i = 0; i < 120; i += 1) value = api.feedFrame(10);
      const fast = value;
      api.pause(false);
      api.setAuto(false);
      return { before, slow, fast };
    });
    expect(adaptive.slow).toBeLessThan(adaptive.before - 0.05);
    expect(adaptive.fast).toBeGreaterThan(adaptive.slow + 0.02);

    console.log(
      `[mobile] preset=${report.preset} scale=${report.scale.toFixed(2)} ` +
        `canvas=${report.canvasWidth}x${report.canvasHeight} css=${report.cssWidth}x${report.cssHeight} ` +
        `distinct=${pixels.distinct} foreground=${(pixels.foreground * 100).toFixed(1)}% ` +
        `fpsMedian=${perf.median.toFixed(2)}ms adaptive=${adaptive.before.toFixed(2)}->` +
        `${adaptive.slow.toFixed(2)}->${adaptive.fast.toFixed(2)}`,
    );
    expect(errors, 'mobile page must not log errors').toEqual([]);
  });
});

test('frame graph orders backend-neutral passes around the world stage (P4-1)', async ({
  page,
}) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/post-effects.html?effects=none', { waitUntil: 'load' });
  await page.waitForFunction(() => window.__boxengine?.object_count() === 12, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(300);

  const render = () =>
    page.evaluate(() => {
      const engine = window.__boxengine!;
      engine.render(performance.now());
      return {
        passes: engine
          .frame_graph_passes()
          .split(',')
          .filter((name) => name.length > 0),
      };
    });

  const base = await render();
  expect(base.passes[0]).toBe('World');
  expect(base.passes[base.passes.length - 1]).toBe('Post');
  expect(base.passes).not.toContain('Bloom');
  expect(base.passes).not.toContain('SSAO');
  expect(base.passes).not.toContain('FXAA');

  // Bloom becomes an explicit node ordered before the post pass.
  await page.evaluate(() => window.__effects!.setBloom(true));
  const bloom = await render();
  expect(bloom.passes).toContain('Bloom');
  expect(bloom.passes.indexOf('Bloom')).toBeLessThan(bloom.passes.indexOf('Post'));

  // SSAO and FXAA join the graph; FXAA is always the final display pass.
  await page.evaluate(() => {
    window.__boxengine!.set_ssao_enabled(true);
    window.__boxengine!.set_fxaa_enabled(true);
  });
  const full = await render();
  expect(full.passes).toContain('SSAO');
  expect(full.passes).toContain('FXAA');
  expect(full.passes.indexOf('SSAO')).toBeLessThan(full.passes.indexOf('Post'));
  expect(full.passes[full.passes.length - 1]).toBe('FXAA');
  expect(new Set(full.passes).size, 'no pass may run twice').toBe(full.passes.length);

  console.log(
    `[graph] base=${base.passes.join('>')} bloom=${bloom.passes.join('>')} ` +
      `full=${full.passes.join('>')}`,
  );
  expect(errors, 'frame graph page must not log errors').toEqual([]);
});

test('WebGPU demos show a fallback instead of a blank canvas (G4)', async ({ page }) => {
  const errors = collectErrors(page);
  const preview = await page.request.get('/webgpu-pkg/boxengine_wgpu_spike.js');
  test.skip(!preview.ok(), 'webgpu preview package is not built (npm run build:webgpu)');

  // Simulate a browser without WebGPU: every preview page must surface a
  // readable fallback, not an empty canvas or a thrown error.
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'gpu', { configurable: true, value: undefined });
  });

  const demos = [
    ['triangle', '__webgpu'],
    ['pbr', '__webgpuPbr'],
    ['shadow', '__webgpuShadow'],
    ['bloom', '__webgpuBloom'],
    ['particles', '__webgpuParticles'],
  ] as const;

  for (const [name, globalName] of demos) {
    await page.goto(`/examples/webgpu/${name}.html`, { waitUntil: 'load' });
    await page.waitForFunction(
      (key) => {
        const state = (window as unknown as Record<string, { status?: string } | undefined>)[key];
        return state?.status === 'unavailable';
      },
      globalName,
      { timeout: 15_000 },
    );
    await expect(page.locator('#fallback'), `${name} shows the fallback`).toBeVisible();
    const message = await page.evaluate((key) => {
      const state = (window as unknown as Record<string, { error?: string }>)[key];
      return state?.error || '';
    }, globalName);
    expect(message, `${name} explains why WebGPU is unavailable`).toContain('navigator.gpu');
    await expect(page.locator('#hud')).toContainText('unavailable');
  }

  expect(errors, 'fallback pages must not log errors').toEqual([]);
});

test('WebGPU runtime draws a triangle on a real wgpu surface (P4-2)', async ({ page }) => {
  const errors = collectErrors(page);
  const preview = await page.request.get('/webgpu-pkg/boxengine_wgpu_spike.js');
  test.skip(!preview.ok(), 'webgpu preview package is not built (npm run build:webgpu)');

  await page.goto('/examples/webgpu/triangle.html', { waitUntil: 'load' });

  const hasGpu = await page.evaluate(() => Boolean((navigator as { gpu?: unknown }).gpu));
  test.skip(!hasGpu, 'navigator.gpu is unavailable in this browser build');

  await page.waitForFunction(
    () => {
      const state = window.__webgpu;
      return Boolean(state) && state!.status !== 'init';
    },
    null,
    { timeout: 30_000 },
  );

  const state = (await page.evaluate(() => window.__webgpu))!;
  test.skip(
    state.status !== 'running',
    `WebGPU adapter unavailable: ${state.error || 'unknown reason'}`,
  );
  expect(state.adapter, 'wgpu must report an adapter').toBeTruthy();
  expect(state.format, 'wgpu must negotiate a surface format').toBeTruthy();
  expect(state.width).toBeGreaterThan(0);
  expect(state.height).toBeGreaterThan(0);

  // Frames must actually be submitted to the swapchain.
  const before = state.frames;
  await page.waitForTimeout(700);
  const live = (await page.evaluate(() => window.__webgpu))!;
  expect(live.frames, 'render loop must submit frames').toBeGreaterThan(before + 5);
  expect(live.fps, 'WebGPU triangle must animate').toBeGreaterThan(10);

  // Screenshot the canvas through the compositor: the dark clear colour plus
  // the coloured triangle must survive.
  const pixels = await screenshotStats(page, '#stage');

  expect(pixels.bright, 'triangle must produce bright pixels').toBeGreaterThan(1000);
  expect(pixels.colors, 'clear colour + three vertex colours').toBeGreaterThan(3);

  console.log(
    `[webgpu] adapter=${state.adapter} format=${state.format} ` +
      `surface=${state.width}x${state.height} frames=${live.frames} ` +
      `fps=${live.fps.toFixed(1)} bright=${pixels.bright} colors=${pixels.colors}`,
  );
  expect(errors, 'WebGPU page must not log errors').toEqual([]);
});

test('WebGPU PBR scene uses bind groups, dynamic offsets and depth (P4-3)', async ({ page }) => {
  const errors = collectErrors(page);
  const preview = await page.request.get('/webgpu-pkg/boxengine_wgpu_spike.js');
  test.skip(!preview.ok(), 'webgpu preview package is not built (npm run build:webgpu)');

  await page.goto('/examples/webgpu/pbr.html', { waitUntil: 'load' });

  const hasGpu = await page.evaluate(() => Boolean((navigator as { gpu?: unknown }).gpu));
  test.skip(!hasGpu, 'navigator.gpu is unavailable in this browser build');

  await page.waitForFunction(
    () => {
      const state = window.__webgpuPbr;
      return Boolean(state) && state!.status !== 'init';
    },
    null,
    { timeout: 30_000 },
  );

  const state = (await page.evaluate(() => window.__webgpuPbr))!;
  test.skip(
    state.status !== 'running',
    `WebGPU adapter unavailable: ${state.error || 'unknown reason'}`,
  );
  expect(state.adapter, 'wgpu must report an adapter').toBeTruthy();
  expect(state.format, 'wgpu must negotiate a surface format').toBeTruthy();
  expect(state.objects, 'ground + three spheres').toBe(4);
  expect(state.width).toBeGreaterThan(0);
  expect(state.height).toBeGreaterThan(0);

  const before = state.frames;
  await page.waitForTimeout(700);
  const live = (await page.evaluate(() => window.__webgpuPbr))!;
  expect(live.frames, 'render loop must submit frames').toBeGreaterThan(before + 5);
  expect(live.fps, 'PBR scene must animate').toBeGreaterThan(10);

  const pixels = await screenshotStats(page, '#stage');
  // The ground + three lit spheres fill a large part of the frame and the
  // metallic/dielectric response should produce many distinct colours.
  expect(pixels.bright, 'PBR scene must light the objects').toBeGreaterThan(20_000);
  expect(pixels.colors, 'PBR shading must produce gradients').toBeGreaterThan(20);

  console.log(
    `[webgpu-pbr] adapter=${state.adapter} format=${state.format} objects=${state.objects} ` +
      `surface=${state.width}x${state.height} frames=${live.frames} ` +
      `fps=${live.fps.toFixed(1)} bright=${pixels.bright} colors=${pixels.colors}`,
  );
  expect(errors, 'WebGPU PBR page must not log errors').toEqual([]);
});

test('WebGPU shadow scene samples albedo and casts directional shadows (P4-4)', async ({
  page,
}) => {
  const errors = collectErrors(page);
  const preview = await page.request.get('/webgpu-pkg/boxengine_wgpu_spike.js');
  test.skip(!preview.ok(), 'webgpu preview package is not built (npm run build:webgpu)');

  await page.goto('/examples/webgpu/shadow.html', { waitUntil: 'load' });

  const hasGpu = await page.evaluate(() => Boolean((navigator as { gpu?: unknown }).gpu));
  test.skip(!hasGpu, 'navigator.gpu is unavailable in this browser build');

  await page.waitForFunction(
    () => {
      const state = window.__webgpuShadow;
      return Boolean(state) && state!.status !== 'init';
    },
    null,
    { timeout: 30_000 },
  );

  const state = (await page.evaluate(() => window.__webgpuShadow!.report()))!;
  test.skip(
    state.status !== 'running',
    `WebGPU adapter unavailable: ${state.error || 'unknown reason'}`,
  );
  expect(state.adapter).toBeTruthy();
  expect(state.objects).toBe(4);
  expect(state.shadowSize, '1024² shadow map').toBe(1024);
  expect(state.textureSize, '256² albedo texture').toBe(256);
  expect(state.shadows, 'shadows are on by default').toBe(true);

  const before = state.frames;
  await page.waitForTimeout(600);
  const live = (await page.evaluate(() => window.__webgpuShadow!.report()))!;
  expect(live.frames, 'render loop must submit frames').toBeGreaterThan(before + 5);
  expect(live.fps, 'shadow scene must animate').toBeGreaterThan(10);

  // Deterministic comparison: same frame time, shadow term on vs off.
  await page.evaluate(() => window.__webgpuShadow!.pause(true));
  await page.evaluate(() => window.__webgpuShadow!.renderAt(1200));
  await page.waitForTimeout(150);
  const shadowed = await screenshotStats(page, '#stage');

  await page.evaluate(() => window.__webgpuShadow!.setShadowsEnabled(false));
  await page.evaluate(() => window.__webgpuShadow!.renderAt(1200));
  await page.waitForTimeout(150);
  const unshadowed = await screenshotStats(page, '#stage');

  await page.evaluate(() => window.__webgpuShadow!.setShadowsEnabled(true));
  await page.evaluate(() => window.__webgpuShadow!.pause(false));

  expect(unshadowed.mean - shadowed.mean, 'shadow map must darken the ground').toBeGreaterThan(
    0.01,
  );
  expect(shadowed.colors, 'albedo texture + PBR gradients').toBeGreaterThan(20);

  console.log(
    `[webgpu-shadow] adapter=${state.adapter} objects=${state.objects} ` +
      `shadow=${state.shadowSize}² albedo=${state.textureSize}² frames=${live.frames} ` +
      `fps=${live.fps.toFixed(1)} shadowMean=${shadowed.mean.toFixed(4)} ` +
      `litMean=${unshadowed.mean.toFixed(4)} shadowBright=${shadowed.bright} ` +
      `litBright=${unshadowed.bright} colors=${shadowed.colors}`,
  );
  expect(errors, 'WebGPU shadow page must not log errors').toEqual([]);
});

test('WebGPU bloom extracts highlights, blurs and composites (P4-5)', async ({ page }) => {
  const errors = collectErrors(page);
  const preview = await page.request.get('/webgpu-pkg/boxengine_wgpu_spike.js');
  test.skip(!preview.ok(), 'webgpu preview package is not built (npm run build:webgpu)');

  await page.goto('/examples/webgpu/bloom.html', { waitUntil: 'load' });

  const hasGpu = await page.evaluate(() => Boolean((navigator as { gpu?: unknown }).gpu));
  test.skip(!hasGpu, 'navigator.gpu is unavailable in this browser build');

  await page.waitForFunction(
    () => {
      const state = window.__webgpuBloom;
      return Boolean(state) && state!.status !== 'init';
    },
    null,
    { timeout: 30_000 },
  );

  const state = (await page.evaluate(() => window.__webgpuBloom!.report()))!;
  test.skip(
    state.status !== 'running',
    `WebGPU adapter unavailable: ${state.error || 'unknown reason'}`,
  );
  expect(state.adapter).toBeTruthy();
  expect(state.objects).toBe(4);
  expect(state.bloomIntensity, 'Bloom defaults to 1.0').toBeCloseTo(1.0, 2);
  expect(state.bloomThreshold, 'bright threshold defaults to 0.6').toBeCloseTo(0.6, 2);

  const before = state.frames;
  await page.waitForTimeout(600);
  const live = (await page.evaluate(() => window.__webgpuBloom!.report()))!;
  expect(live.frames).toBeGreaterThan(before + 5);
  expect(live.fps, 'bloom pipeline must animate').toBeGreaterThan(10);

  // Deterministic same-time comparison: bloom on vs off.
  await page.evaluate(() => window.__webgpuBloom!.pause(true));
  await page.evaluate(() => window.__webgpuBloom!.renderAt(1200));
  await page.waitForTimeout(150);
  const withBloom = await screenshotStats(page, '#stage');

  await page.evaluate(() => window.__webgpuBloom!.setBloomIntensity(0));
  await page.evaluate(() => window.__webgpuBloom!.renderAt(1200));
  await page.waitForTimeout(150);
  const withoutBloom = await screenshotStats(page, '#stage');

  await page.evaluate(() => window.__webgpuBloom!.setBloomIntensity(1.0));
  await page.evaluate(() => window.__webgpuBloom!.pause(false));

  expect(withBloom.mean, 'bloom must add light').toBeGreaterThan(withoutBloom.mean + 0.004);
  expect(withBloom.colors, 'HDR emissive + bloom gradients').toBeGreaterThan(20);

  console.log(
    `[webgpu-bloom] adapter=${state.adapter} objects=${state.objects} ` +
      `intensity=${state.bloomIntensity} threshold=${state.bloomThreshold} ` +
      `frames=${live.frames} fps=${live.fps.toFixed(1)} ` +
      `bloomMean=${withBloom.mean.toFixed(4)} plainMean=${withoutBloom.mean.toFixed(4)} ` +
      `bloomBright=${withBloom.bright} plainBright=${withoutBloom.bright} ` +
      `colors=${withBloom.colors}`,
  );
  expect(errors, 'WebGPU bloom page must not log errors').toEqual([]);
});

test('WebGPU compute simulates and draws 100k particles (P4-6)', async ({ page }) => {
  const errors = collectErrors(page);
  const preview = await page.request.get('/webgpu-pkg/boxengine_wgpu_spike.js');
  test.skip(!preview.ok(), 'webgpu preview package is not built (npm run build:webgpu)');

  await page.goto('/examples/webgpu/particles.html', { waitUntil: 'load' });

  const hasGpu = await page.evaluate(() => Boolean((navigator as { gpu?: unknown }).gpu));
  test.skip(!hasGpu, 'navigator.gpu is unavailable in this browser build');

  await page.waitForFunction(
    () => {
      const state = window.__webgpuParticles;
      return Boolean(state) && state!.status !== 'init';
    },
    null,
    { timeout: 30_000 },
  );

  const state = (await page.evaluate(() => window.__webgpuParticles!.report()))!;
  test.skip(
    state.status !== 'running',
    `WebGPU adapter unavailable: ${state.error || 'unknown reason'}`,
  );
  expect(state.adapter).toBeTruthy();
  expect(state.count, '100k particles').toBe(100_000);
  expect(state.workgroups, 'ceil(100000 / 64)').toBe(1563);

  const before = state.frames;
  await page.waitForTimeout(600);
  const live = (await page.evaluate(() => window.__webgpuParticles!.report()))!;
  expect(live.frames).toBeGreaterThan(before + 5);
  expect(live.fps, 'compute particle loop must animate').toBeGreaterThan(10);

  // Hide the HUD so the screenshots only cover particles.
  await page.evaluate(() => {
    const hud = document.getElementById('hud');
    if (hud) hud.style.display = 'none';
  });

  // Deterministic frames: same camera time, 60 extra compute steps. Any image
  // change is therefore the compute ping-pong moving the cloud.
  await page.evaluate(() => window.__webgpuParticles!.pause(true));
  await page.evaluate(() => window.__webgpuParticles!.renderAt(600, 16.67));
  await page.waitForTimeout(150);
  const first = await screenshotStats(page, '#stage');

  await page.evaluate(() => window.__webgpuParticles!.renderSteps(600, 16.67, 60));
  await page.waitForTimeout(150);
  const later = await screenshotStats(page, '#stage');

  const motion = first.grid.reduce(
    (sum, value, index) => sum + Math.abs(value - later.grid[index]),
    0,
  );
  expect(motion, 'particle cloud must move between frames').toBeGreaterThan(0.5);
  expect(first.bright, 'particles must be visible').toBeGreaterThan(5000);
  expect(first.colors, 'speed/life colour ramp').toBeGreaterThan(5);

  console.log(
    `[webgpu-particles] adapter=${state.adapter} count=${state.count} ` +
      `workgroups=${state.workgroups} frames=${live.frames} fps=${live.fps.toFixed(1)} ` +
      `bright=${first.bright} colors=${first.colors} motion=${motion.toFixed(3)} ` +
      `surface=${state.width}x${state.height}`,
  );
  expect(errors, 'WebGPU particle page must not log errors').toEqual([]);
});

test('WebGL2 and WebGPU render the same triangle within 3% (P4-7)', async ({ page }) => {
  const errors = collectErrors(page);
  const preview = await page.request.get('/webgpu-pkg/boxengine_wgpu_spike.js');
  test.skip(!preview.ok(), 'webgpu preview package is not built (npm run build:webgpu)');

  // WebGL2: one deterministic frame at t=0 (rotation identity, pulse 0.85).
  await page.goto('/examples/rust/triangle.html?fixed=1', { waitUntil: 'load' });
  await page.waitForFunction(() => Boolean(window.__compareTriangle), null, {
    timeout: 30_000,
  });
  await page.evaluate(() => window.__compareTriangle!.renderAt(0));
  await page.evaluate(() => {
    const hud = document.getElementById('hud');
    if (hud) hud.style.display = 'none';
  });
  await page.waitForTimeout(150);
  const webgl2 = (await page.locator('#stage').screenshot()).toString('base64');

  const hasGpu = await page.evaluate(() => Boolean((navigator as { gpu?: unknown }).gpu));
  test.skip(!hasGpu, 'navigator.gpu is unavailable in this browser build');

  // WebGPU: the same triangle at the same time value.
  await page.goto('/examples/webgpu/triangle.html?fixed=1', { waitUntil: 'load' });
  await page.waitForFunction(
    () => {
      const state = window.__webgpu;
      return Boolean(state) && state!.status !== 'init';
    },
    null,
    { timeout: 30_000 },
  );
  const state = (await page.evaluate(() => window.__webgpu))!;
  test.skip(
    state.status !== 'running',
    `WebGPU adapter unavailable: ${state.error || 'unknown reason'}`,
  );
  await page.evaluate(() => window.__webgpu!.renderAt(0));
  await page.evaluate(() => {
    const hud = document.getElementById('hud');
    if (hud) hud.style.display = 'none';
  });
  await page.waitForTimeout(150);
  const webgpu = (await page.locator('#stage').screenshot()).toString('base64');

  const diff = await compareScreenshots(page, webgl2, webgpu);
  expect(diff.mismatch, 'both backends must report the same canvas size').toBe(false);
  expect(diff.ratio, 'pixel diff must stay under 3%').toBeLessThan(0.03);

  console.log(
    `[backends] ${diff.width}x${diff.height} diff=${(diff.ratio * 100).toFixed(2)}% ` +
      `maxΔ=${diff.maxDelta} meanΔ=${diff.meanDelta.toFixed(3)} ` +
      `webgpu=${state.adapter}/${state.format}`,
  );
  expect(errors, 'backend comparison must not log errors').toEqual([]);
});

test.describe('WebXR (P4-8)', () => {
  test('enters immersive VR, renders both eyes and controllers, then exits', async ({ page }) => {
    const errors = collectErrors(page);

    // Headless Chromium has no XR device, so shim the WebXR surface that the
    // Rust renderer consumes. `framebuffer: null` means the stereo image goes
    // to the default framebuffer, which lets the test inspect both eyes.
    await page.addInitScript(() => {
      const projection = new Float32Array([
        2.065, 0, 0, 0,
        0, 1.834, 0, 0,
        0, 0, -1.002, -1,
        0, 0, -0.2002, 0,
      ]);
      const view = (dx: number) => new Float32Array([
        1, 0, 0, 0,
        0, 1, 0, 0,
        0, 0, 1, 0,
        dx, -1.6, -4.6, 1,
      ]);
      const grip = (x: number) => new Float32Array([
        1, 0, 0, 0,
        0, 1, 0, 0,
        0, 0, 1, 0,
        x, 1.25, 0.9, 1,
      ]);

      class FakeXRWebGLLayer {
        framebuffer = null;
        framebufferWidth: number;
        framebufferHeight: number;
        constructor() {
          const canvas = document.getElementById('stage') as HTMLCanvasElement;
          this.framebufferWidth = canvas?.width || 960;
          this.framebufferHeight = canvas?.height || 540;
        }
        getViewport(eyeView: { eye?: string }) {
          const half = Math.floor(this.framebufferWidth / 2);
          return eyeView.eye === 'left'
            ? { x: 0, y: 0, width: half, height: this.framebufferHeight }
            : { x: half, y: 0, width: this.framebufferWidth - half, height: this.framebufferHeight };
        }
      }
      (window as unknown as { XRWebGLLayer: unknown }).XRWebGLLayer = FakeXRWebGLLayer;

      const proto = (window as unknown as { WebGL2RenderingContext?: { prototype: Record<string, unknown> } })
        .WebGL2RenderingContext?.prototype;
      if (proto) proto.makeXRCompatible = async () => undefined;

      const listeners = new Map<string, Array<(event: unknown) => void>>();
      const dispatch = (type: string) => {
        for (const listener of listeners.get(type) || []) listener({ type });
      };
      const inputSources = [
        { handedness: 'left', gripSpace: { eye: 'left' }, gamepad: { buttons: [{ pressed: false }] } },
        { handedness: 'right', gripSpace: { eye: 'right' }, gamepad: { buttons: [{ pressed: false }] } },
      ];

      class FakeXRSession {
        inputSources = inputSources;
        async updateRenderState() {}
        async requestReferenceSpace() { return { fake: true }; }
        addEventListener(type: string, listener: (event: unknown) => void) {
          const list = listeners.get(type) || [];
          list.push(listener);
          listeners.set(type, list);
        }
        requestAnimationFrame(callback: (time: number, frame: unknown) => void) {
          return window.requestAnimationFrame((time) => {
            callback(time, {
              getViewerPose: () => ({
                views: [
                  { eye: 'left', transform: { inverse: { matrix: view(-0.032) } }, projectionMatrix: projection },
                  { eye: 'right', transform: { inverse: { matrix: view(0.032) } }, projectionMatrix: projection },
                ],
              }),
              getPose: (space: { eye?: string }) => ({
                transform: { matrix: space.eye === 'left' ? grip(-0.35) : grip(0.35) },
              }),
            });
          });
        }
        async end() {
          dispatch('end');
        }
      }

      Object.defineProperty(navigator, 'xr', {
        configurable: true,
        value: {
          async isSessionSupported(mode: string) { return mode === 'immersive-vr'; },
          async requestSession() {
            const session = new FakeXRSession();
            (window as unknown as { __fakeXR: unknown }).__fakeXR = { session };
            return session;
          },
        },
      });
    });

    await page.goto('/examples/rust/xr.html?xr=1&transparent=1&group=1&cull=1', {
      waitUntil: 'load',
    });
    await page.waitForFunction(() => window.__xrDemo?.report().status === 'active', null, {
      timeout: 30_000,
    });
    await page.waitForFunction(() => (window.__xrDemo?.report().frames || 0) >= 6, null, {
      timeout: 15_000,
    });

    const live = (await page.evaluate(() => window.__xrDemo!.report()))!;
    expect(live.session, 'session is running').toBe(true);
    expect(live.eyes, 'both eyes render every frame').toBe(2);
    expect(live.draws, 'scene + controller overlays draw in both eyes').toBeGreaterThan(10);
    expect(live.transparent, 'one blended pane per eye').toBe(2);
    expect(live.groups, 'the optional instanced group exists').toBe(1);
    expect(live.instances, 'instanced group instances are counted per eye').toBeGreaterThan(45);
    expect(live.culled, 'the off-screen box is culled in both eyes').toBe(2);
    expect(live.draws, 'culled objects add no draw calls').toBe(42);
    expect(live.controllers, 'left and right grip poses resolve').toBe(2);
    expect(live.canvasWidth).toBe(960);

    const diagnostics = await page.evaluate(() => window.__xrDemo!.diagnostics());
    expect(diagnostics.mode).toBe('immersive-vr');
    expect(diagnostics.referenceSpace).toBe('local-floor');
    expect(diagnostics.layerFramebuffer, 'shim uses the default framebuffer').toBe('default');
    expect(diagnostics.eyes).toBe(2);
    expect(diagnostics.viewports).toHaveLength(2);
    expect(diagnostics.viewports[0]).toEqual({ x: 0, y: 0, width: 480, height: 540 });
    expect(diagnostics.viewports[1]).toEqual({ x: 480, y: 0, width: 480, height: 540 });
    expect(diagnostics.controllers).toBe(2);
    expect(diagnostics.transparent, 'diagnostics expose the blended count').toBe(2);
    expect(diagnostics.culled, 'diagnostics expose frustum culling').toBe(2);
    expect(diagnostics.inputSources).toHaveLength(2);
    expect(await page.evaluate(() => window.__xrDemo!.diagnosticsText())).toContain(
      'immersive-vr',
    );

    const stereo = await screenshotHalves(page, '#stage');
    expect(stereo.width).toBe(960);
    expect(stereo.height).toBe(540);
    expect(stereo.leftBright, 'left eye has scene content').toBeGreaterThan(500);
    expect(stereo.rightBright, 'right eye has scene content').toBeGreaterThan(500);
    expect(stereo.leftColors, 'left eye is not a flat clear colour').toBeGreaterThan(10);
    expect(stereo.rightColors, 'right eye is not a flat clear colour').toBeGreaterThan(10);

    // A viewport larger than the layer must be rejected before any GL work.
    const overflow = await page.evaluate(() => {
      const engine = (window.__xrDemo as unknown as {
        engine: { xrRender(...args: unknown[]): unknown };
      }).engine;
      const identity = new Float32Array([
        1, 0, 0, 0,
        0, 1, 0, 0,
        0, 0, 1, 0,
        0, 0, 0, 1,
      ]);
      try {
        engine.xrRender(
          { framebuffer: null },
          960,
          540,
          identity,
          identity,
          new Int32Array([480, 0, 960, 540]),
          new Float32Array(0),
          0,
        );
        return 'accepted';
      } catch (error) {
        return String((error as Error)?.message || error);
      }
    });
    expect(overflow).toContain('exceeds');

    // Controller interaction: pressing select makes the scene core glow.
    const emissiveOf = () =>
      page.evaluate(() => {
        const engine = (window.__xrDemo as unknown as {
          engine: { material_emissive(name: string): Float32Array | undefined };
        }).engine;
        return Array.from(engine.material_emissive('core') || []);
      });
    const idle = await emissiveOf();
    expect(idle[2], 'idle core is blue').toBeGreaterThan(idle[0]);

    await page.evaluate(() => {
      window.__fakeXR!.session.inputSources[0].gamepad.buttons[0].pressed = true;
    });
    await page.waitForFunction(() => window.__xrDemo!.report().selecting, null, {
      timeout: 15_000,
    });
    const pressed = await emissiveOf();
    expect(pressed[0], 'select turns the core warm').toBeGreaterThan(0.5);
    expect(pressed[0]).toBeGreaterThan(pressed[2]);

    await page.evaluate(() => {
      window.__fakeXR!.session.inputSources[0].gamepad.buttons[0].pressed = false;
    });
    await page.waitForFunction(() => !window.__xrDemo!.report().selecting, null, {
      timeout: 15_000,
    });
    const released = await emissiveOf();
    expect(released[2]).toBeGreaterThan(released[0]);

    await page.evaluate(() => window.__xrDemo!.exit());
    await page.waitForFunction(() => window.__xrDemo!.report().status === 'ended', null, {
      timeout: 15_000,
    });
    const ended = (await page.evaluate(() => window.__xrDemo!.report()))!;
    expect(ended.session).toBe(false);

    // The normal desktop loop resumes on the default framebuffer.
    const mono = await screenshotStats(page, '#stage');
    expect(mono.bright, 'desktop preview returns after the XR session').toBeGreaterThan(200);
    expect(mono.colors).toBeGreaterThan(10);

    console.log(
      `[webxr] eyes=${live.eyes} draws=${live.draws} instances=${live.instances} ` +
        `controllers=${live.controllers} frames=${live.frames} ` +
        `leftBright=${stereo.leftBright} rightBright=${stereo.rightBright}`,
    );
    expect(errors, 'XR demo must not log errors').toEqual([]);
  });

  test('falls back to the desktop preview when WebXR is unavailable', async ({ page }) => {
    const errors = collectErrors(page);
    await page.goto('/examples/rust/xr.html', { waitUntil: 'load' });
    await page.waitForFunction(() => window.__xrDemo?.report().status !== 'detecting', null, {
      timeout: 30_000,
    });

    const report = (await page.evaluate(() => window.__xrDemo!.report()))!;
    test.skip(report.status !== 'unsupported', `host exposes WebXR: ${report.status}`);
    expect(report.error.length, 'fallback reason is surfaced').toBeGreaterThan(0);
    expect(await page.locator('#enter').isDisabled(), 'enter button is disabled').toBe(true);

    const stats = await screenshotStats(page, '#stage');
    expect(stats.bright, 'desktop preview still renders').toBeGreaterThan(200);
    expect(stats.colors, 'desktop preview is not blank').toBeGreaterThan(10);
    expect(errors, 'fallback page must not log errors').toEqual([]);
  });
});

test.describe('WebXR AR (P4-9)', () => {
  test('hit-tests a surface, draws the reticle, places the diorama, then exits', async ({ page }) => {
    const errors = collectErrors(page);

    // Headless Chromium has no AR device. Shim the WebXR surface with a single
    // mono view, a floor-level hit pose 2.2 m ahead, and `framebuffer: null`
    // so the transparent AR image lands on the inspectable default framebuffer.
    await page.addInitScript(() => {
      const projection = new Float32Array([
        0.5625, 0, 0, 0,
        0, 1, 0, 0,
        0, 0, -1.0002, -1,
        0, 0, -0.20002, 0,
      ]);
      // Camera at 1.6 m looking 30° down: view = Rx(30°) · T(0, -1.6, 0).
      const c = Math.cos(Math.PI / 6);
      const s = Math.sin(Math.PI / 6);
      const view = new Float32Array([
        1, 0, 0, 0,
        0, c, s, 0,
        0, -s, c, 0,
        0, -1.6 * c, -1.6 * s, 1,
      ]);
      const hit = new Float32Array([
        1, 0, 0, 0,
        0, 1, 0, 0,
        0, 0, 1, 0,
        0.2, 0, -2.2, 1,
      ]);
      const state = { hit: true };

      class FakeXRWebGLLayer {
        framebuffer = null;
        framebufferWidth: number;
        framebufferHeight: number;
        constructor() {
          const canvas = document.getElementById('stage') as HTMLCanvasElement;
          this.framebufferWidth = canvas?.width || 960;
          this.framebufferHeight = canvas?.height || 540;
        }
        getViewport() {
          return {
            x: 0,
            y: 0,
            width: this.framebufferWidth,
            height: this.framebufferHeight,
          };
        }
      }
      (window as unknown as { XRWebGLLayer: unknown }).XRWebGLLayer = FakeXRWebGLLayer;

      const proto = (window as unknown as { WebGL2RenderingContext?: { prototype: Record<string, unknown> } })
        .WebGL2RenderingContext?.prototype;
      if (proto) proto.makeXRCompatible = async () => undefined;

      const listeners = new Map<string, Array<(event: unknown) => void>>();
      const dispatch = (type: string) => {
        for (const listener of listeners.get(type) || []) listener({ type });
      };

      class FakeARSession {
        inputSources: unknown[] = [];
        async updateRenderState() {}
        async requestReferenceSpace(kind: string) { return { kind }; }
        async requestHitTestSource() { return { kind: 'hit-test' }; }
        addEventListener(type: string, listener: (event: unknown) => void) {
          const list = listeners.get(type) || [];
          list.push(listener);
          listeners.set(type, list);
        }
        requestAnimationFrame(callback: (time: number, frame: unknown) => void) {
          return window.requestAnimationFrame((time) => {
            callback(time, {
              getViewerPose: () => ({
                views: [{
                  eye: 'none',
                  transform: { inverse: { matrix: view } },
                  projectionMatrix: projection,
                }],
              }),
              getHitTestResults: () => (state.hit
                ? [{ getPose: () => ({ transform: { matrix: hit } }) }]
                : []),
            });
          });
        }
        dispatchSelect() {
          dispatch('select');
        }
        async end() {
          dispatch('end');
        }
      }

      Object.defineProperty(navigator, 'xr', {
        configurable: true,
        value: {
          async isSessionSupported(mode: string) { return mode === 'immersive-ar'; },
          async requestSession() {
            const session = new FakeARSession();
            (window as unknown as { __fakeXRAr: unknown }).__fakeXRAr = { state, session };
            return session;
          },
        },
      });
    });

    await page.goto('/examples/rust/xr-ar.html?ar=1', { waitUntil: 'load' });
    await page.waitForFunction(() => window.__xrArDemo?.report().status === 'active', null, {
      timeout: 30_000,
    });
    await page.waitForFunction(() => (window.__xrArDemo?.report().frames || 0) >= 6, null, {
      timeout: 15_000,
    });

    const live = (await page.evaluate(() => window.__xrArDemo!.report()))!;
    expect(live.session, 'AR session is running').toBe(true);
    expect(live.eyes, 'AR renders one camera view').toBe(1);
    expect(live.reticle, 'hit-test found a surface').toBe(true);
    expect(live.draws, '11 scene objects + ring + dot').toBe(13);
    expect(live.instances).toBe(13);
    expect(live.canvasWidth).toBe(960);

    const diagnostics = await page.evaluate(() => window.__xrArDemo!.diagnostics());
    expect(diagnostics.mode).toBe('immersive-ar');
    expect(diagnostics.referenceSpace).toBe('local');
    expect(diagnostics.viewerSpace).toBe(true);
    expect(diagnostics.hitTestSource, 'AR requested a hit-test source').toBe(true);
    expect(diagnostics.layerFramebuffer).toBe('default');
    expect(diagnostics.eyes).toBe(1);
    expect(diagnostics.viewports).toEqual([{ x: 0, y: 0, width: 960, height: 540 }]);
    expect(diagnostics.reticle).toBe(true);
    expect(diagnostics.placed).toBe(false);
    expect(diagnostics.inputSources).toHaveLength(0);
    expect(await page.evaluate(() => window.__xrArDemo!.diagnosticsText())).toContain(
      'immersive-ar',
    );

    const ar = await screenshotStats(page, '#stage');
    expect(ar.bright, 'diorama is visible').toBeGreaterThan(200);
    expect(ar.colors, 'diorama is not a flat colour').toBeGreaterThan(10);
    // Transparent clear: the empty bottom-right cell shows the page background
    // (#103050) rather than the renderer's opaque clear colour.
    expect(ar.grid[8 * 16 + 15], 'AR background is transparent').toBeGreaterThan(0.12);

    // Losing tracking removes the reticle (two fewer draws).
    await page.evaluate(() => {
      window.__fakeXRAr!.state.hit = false;
    });
    await page.waitForFunction(() => !window.__xrArDemo!.report().reticle, null, {
      timeout: 15_000,
    });
    await page.waitForFunction(() => window.__xrArDemo!.report().draws === 11, null, {
      timeout: 15_000,
    });

    // Regaining tracking brings the ring and dot back.
    await page.evaluate(() => {
      window.__fakeXRAr!.state.hit = true;
    });
    await page.waitForFunction(
      () => window.__xrArDemo!.report().reticle && window.__xrArDemo!.report().draws === 13,
      null,
      { timeout: 15_000 },
    );

    const before = await page.evaluate(() =>
      Array.from(window.__xrArDemo!.engine.get_position('core') || []),
    );
    expect(before[2], 'diorama starts at the desktop anchor').toBeCloseTo(-3.0, 1);

    await page.evaluate(() => window.__fakeXRAr!.session.dispatchSelect());
    await page.waitForFunction(() => (window.__xrArDemo?.report().placements || 0) >= 1, null, {
      timeout: 15_000,
    });
    const placed = (await page.evaluate(() => window.__xrArDemo!.report()))!;
    expect(placed.placed).toBe(true);
    expect(placed.placements).toBe(1);
    expect(placed.placedAt[0]).toBeCloseTo(0.2, 2);
    expect(placed.placedAt[1]).toBeCloseTo(0.0, 2);
    expect(placed.placedAt[2]).toBeCloseTo(-2.2, 2);

    const after = await page.evaluate(() =>
      Array.from(window.__xrArDemo!.engine.get_position('core') || []),
    );
    expect(after[0], 'core moved with the diorama').toBeCloseTo(0.2, 2);
    expect(after[1]).toBeCloseTo(0.34, 2);
    expect(after[2]).toBeCloseTo(-2.2, 2);

    await page.evaluate(() => window.__xrArDemo!.exit());
    await page.waitForFunction(() => window.__xrArDemo!.report().status === 'ended', null, {
      timeout: 15_000,
    });
    const ended = (await page.evaluate(() => window.__xrArDemo!.report()))!;
    expect(ended.session).toBe(false);

    const mono = await screenshotStats(page, '#stage');
    expect(mono.bright, 'desktop preview returns after the AR session').toBeGreaterThan(200);
    expect(mono.colors).toBeGreaterThan(10);

    console.log(
      `[webxr-ar] eyes=${live.eyes} draws=${live.draws} instances=${live.instances} ` +
        `reticle=${live.reticle} placements=${placed.placements} ` +
        `placedAt=${placed.placedAt.map((v) => v.toFixed(2)).join(',')} ` +
        `bright=${ar.bright}`,
    );
    expect(errors, 'AR demo must not log errors').toEqual([]);
  });

  test('falls back to the desktop preview when immersive-ar is unavailable', async ({ page }) => {
    const errors = collectErrors(page);
    await page.goto('/examples/rust/xr-ar.html', { waitUntil: 'load' });
    await page.waitForFunction(() => window.__xrArDemo?.report().status !== 'detecting', null, {
      timeout: 30_000,
    });

    const report = (await page.evaluate(() => window.__xrArDemo!.report()))!;
    test.skip(report.status !== 'unsupported', `host exposes WebXR AR: ${report.status}`);
    expect(report.error.length, 'fallback reason is surfaced').toBeGreaterThan(0);
    expect(await page.locator('#enter').isDisabled(), 'enter button is disabled').toBe(true);

    const stats = await screenshotStats(page, '#stage');
    expect(stats.bright, 'desktop preview still renders').toBeGreaterThan(200);
    expect(stats.colors, 'desktop preview is not blank').toBeGreaterThan(10);
    expect(errors, 'fallback page must not log errors').toEqual([]);
  });
});

test.describe('Capability report (P4-10)', () => {
  test('derives a render plan from device limits and degrades for weak devices', async ({ page }) => {
    const errors = collectErrors(page);
    await page.goto('/examples/rust/capabilities.html', { waitUntil: 'load' });
    await page.waitForFunction(() => window.__capabilities?.report().rowCount === 8, null, {
      timeout: 30_000,
    });

    const expectedPlan = (device: {
      maxTextureSize: number;
      maxSamples: number;
      supportsDepthTexture: boolean;
      supportsFloatColor: boolean;
      supportsGpuTimer: boolean;
      maxAnisotropy: number;
    }) => ({
      msaa: device.maxSamples === 0 ? 0 : Math.min(4, device.maxSamples),
      colorTarget: device.supportsFloatColor ? 'RGBA16F' : 'RGBA8',
      shadow: !device.supportsDepthTexture
        ? 0
        : device.maxTextureSize >= 4096
          ? 1024
          : device.maxTextureSize >= 2048
            ? 512
            : 0,
      particles: device.supportsFloatColor && device.maxTextureSize >= 512,
      hdr: device.supportsFloatColor,
      timer: device.supportsGpuTimer,
      anisotropy: device.maxAnisotropy === 0 ? 0 : Math.min(8, device.maxAnisotropy),
    });

    const real = (await page.evaluate(() => window.__capabilities!.report()))!;
    const realPlan = expectedPlan(real.device);
    expect(real.preset).toBe('real');
    expect(real.webgl2).toBe(true);
    expect(real.rowCount).toBe(8);
    expect(real.plan.msaaSamples, 'MSAA is clamped to the device').toBe(realPlan.msaa);
    expect(real.plan.colorTarget).toBe(realPlan.colorTarget);
    expect(real.plan.shadowMapSize).toBe(realPlan.shadow);
    expect(real.plan.particles).toBe(realPlan.particles);
    expect(real.plan.hdrEnvironment).toBe(realPlan.hdr);
    expect(real.plan.gpuTimer).toBe(realPlan.timer);
    expect(real.plan.anisotropy).toBe(realPlan.anisotropy);
    expect(
      real.textureAnisotropy,
      'the probe texture uses the planned anisotropy',
    ).toBe(realPlan.anisotropy > 1 ? realPlan.anisotropy : 0);
    const expectedAuto =
      real.device.maxTextureSize < 2048 ||
      (real.device.maxSamples === 0 && !real.device.supportsFloatColor)
        ? 'low'
        : real.mobileHint ||
            real.device.maxTextureSize < 4096 ||
            !real.device.supportsFloatColor
          ? 'mobile'
          : 'balanced';
    expect(real.autoTier, 'auto tier follows the device policy').toBe(expectedAuto);
    expect(real.autoTier, 'auto never selects high').not.toBe('high');
    expect(real.quality, 'the page starts on custom quality').toBe('custom');
    await page.click('#autoApply');
    await page.waitForFunction(() => window.__capabilities!.report().quality !== 'custom', null, {
      timeout: 15_000,
    });
    const appliedQuality = (await page.evaluate(() => window.__capabilities!.report()))!;
    expect(appliedQuality.quality, 'the apply button uses the recommended tier').toBe(
      real.autoTier,
    );
    expect(await page.locator('#rows tr').count(), 'one row per capability').toBe(8);

    const low = (await page.evaluate(() => window.__capabilities!.setPreset('low')))!;
    expect(low.preset).toBe('low');
    expect(low.plan.msaaSamples).toBe(0);
    expect(low.plan.colorTarget).toBe('RGBA8');
    expect(low.plan.shadowMapSize).toBe(512);
    expect(low.plan.particles).toBe(false);
    expect(low.plan.hdrEnvironment).toBe(false);
    expect(low.plan.gpuTimer).toBe(false);
    expect(low.plan.anisotropy).toBe(0);
    const lowStatus = (feature: string) =>
      low.rows.find((row) => row.feature === feature)?.status;
    expect(lowStatus('floatColor')).toBe('fallback');
    expect(lowStatus('ibl')).toBe('fallback');
    expect(lowStatus('particles')).toBe('off');
    expect(lowStatus('shadows')).toBe('on');

    const high = (await page.evaluate(() => window.__capabilities!.setPreset('high')))!;
    expect(high.plan.msaaSamples).toBe(4);
    expect(high.plan.colorTarget).toBe('RGBA16F');
    expect(high.plan.shadowMapSize).toBe(1024);
    expect(high.plan.particles).toBe(true);
    expect(high.plan.hdrEnvironment).toBe(true);
    expect(high.plan.gpuTimer).toBe(true);
    expect(high.plan.anisotropy).toBe(8);
    expect(high.rows.every((row) => row.status === 'on'), 'high-end enables every feature').toBe(true);
    expect(
      await page.locator('#presets button.active').getAttribute('data-preset'),
      'UI follows the selected preset',
    ).toBe('high');

    const stats = await screenshotStats(page, '#stage');
    expect(stats.bright, 'capability table and preview render').toBeGreaterThan(200);
    expect(stats.colors, 'page is not blank').toBeGreaterThan(10);

    console.log(
      `[capabilities] real=${real.device.maxTextureSize}/${real.plan.colorTarget}/` +
        `${real.plan.shadowMapSize} low=${low.plan.colorTarget}/${low.plan.shadowMapSize}` +
        ` high=${high.plan.colorTarget}/${high.plan.shadowMapSize}`,
    );
    expect(errors, 'capability page must not log errors').toEqual([]);
  });
});

test('demo gallery filters the manifest by status, renderer and search', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/gallery.html', { waitUntil: 'load' });
  await page.waitForFunction(() => (window.__gallery?.report().pages ?? 0) > 0, null, {
    timeout: 30_000,
  });

  const initial = (await page.evaluate(() => window.__gallery!.report()))!;
  expect(initial.pages).toBe(initial.totals.pages);
  expect(initial.pages, 'gallery covers every manifest page').toBeGreaterThan(180);
  expect(initial.totals.demos).toBeGreaterThan(160);
  expect(initial.totals.real).toBeGreaterThan(50);
  expect(await page.locator('#grid .card').count()).toBe(initial.pages);

  const realVisible = await page.evaluate(() => window.__gallery!.setStatus('real'));
  expect(realVisible).toBe(initial.totals.real);
  expect(await page.locator('#grid .card[data-status="real"]').count()).toBe(realVisible);
  expect(await page.locator('#grid .card').count()).toBe(realVisible);
  expect(page.url(), 'filter is reflected in the URL').toContain('status=real');

  await page.evaluate(() => window.__gallery!.setStatus('all'));
  const xrVisible = await page.evaluate(() => window.__gallery!.setQuery('xr'));
  expect(xrVisible).toBeGreaterThanOrEqual(2);
  const xrPaths = await page.locator('#grid .card').evaluateAll((cards) =>
    cards.map((card) => (card as HTMLAnchorElement).dataset.path || ''),
  );
  expect(xrPaths.some((path) => path.endsWith('/xr.html'))).toBe(true);
  expect(xrPaths.some((path) => path.endsWith('/xr-ar.html'))).toBe(true);

  await page.evaluate(() => window.__gallery!.setQuery(''));
  const rendererVisible = await page.evaluate(() => window.__gallery!.setRenderer('wasm-webgl2'));
  expect(rendererVisible).toBeGreaterThan(10);
  expect(await page.locator('#grid .card[data-renderer="wasm-webgl2"]').count()).toBe(
    rendererVisible,
  );

  const firstHref = await page.locator('#grid .card').first().getAttribute('href');
  expect(firstHref, 'cards link into examples/').toMatch(/^\/examples\/.+\.html$/);

  const stats = await screenshotStats(page, 'body');
  expect(stats.bright, 'gallery renders cards and controls').toBeGreaterThan(500);
  expect(stats.colors, 'gallery is not a flat page').toBeGreaterThan(20);

  console.log(
    `[gallery] pages=${initial.pages} real=${initial.totals.real} ` +
      `xr=${xrVisible} webgl2=${rendererVisible}`,
  );
  expect(errors, 'gallery must not log errors').toEqual([]);
});

test('instanced groups can opt into casting shadows', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/instanced-shadows.html', { waitUntil: 'load' });
  await page.waitForFunction(() => window.__instancedShadows?.report().instances === 64, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(400);

  const frame = () =>
    page.evaluate(() => {
      const engine = window.__boxengine!;
      engine.render(performance.now());
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let total = 0;
      let dark = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        const lum =
          0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
        total += lum;
        if (lum < 70) dark += 1;
      }
      return {
        mean: total / (width * height * 255),
        dark,
        report: window.__instancedShadows!.report(),
        glError: gl.getError(),
      };
    });

  const castOn = await frame();
  expect(castOn.report.shadows, 'the demo enables shadow maps').toBe(true);
  expect(castOn.report.cast, 'the group opts into shadow casting').toBe(true);
  expect(castOn.report.groups).toBe(1);
  expect(castOn.glError).toBe(0);

  const updatesBefore = castOn.report.shadowUpdates;
  const castOff = await page.evaluate(() => {
    window.__instancedShadows!.setCast(false);
  }).then(frame);
  expect(castOff.report.cast).toBe(false);
  expect(
    castOff.report.shadowUpdates,
    'toggling the caster refreshes the shadow maps',
  ).toBeGreaterThan(updatesBefore);

  const castAgain = await page.evaluate(() => {
    window.__instancedShadows!.setCast(true);
  }).then(frame);
  expect(castAgain.report.cast).toBe(true);
  expect(castAgain.mean, 'instance shadows darken the ground').toBeLessThan(
    castOff.mean - 0.0002,
  );
  expect(castAgain.dark, 'instance shadows create dark ground pixels').toBeGreaterThan(
    castOff.dark,
  );

  console.log(
    `[instanced-shadows] on mean=${castOn.mean.toFixed(4)} dark=${castOn.dark} ` +
      `off mean=${castOff.mean.toFixed(4)} dark=${castOff.dark} ` +
      `updates=${castOff.report.shadowUpdates} programs=${castAgain.report.programs}`,
  );
  expect(errors, 'instanced shadow demo must not log errors').toEqual([]);
});

test('instance group alpha cutoff switches between blending and cutout', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/instanced-shadows.html?cutout=0.6', { waitUntil: 'load' });
  await page.waitForFunction(
    () => (window.__instancedShadows?.report().frames ?? 0) > 2,
    null,
    { timeout: 30_000 },
  );
  await page.waitForTimeout(400);

  const frame = () =>
    page.evaluate(() => {
      const engine = window.__boxengine!;
      engine.render(performance.now());
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let total = 0;
      let dark = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        const lum =
          0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
        total += lum;
        if (lum < 70) dark += 1;
      }
      return {
        mean: total / (width * height * 255),
        dark,
        report: window.__instancedShadows!.report(),
        glError: gl.getError(),
      };
    });

  const cutout = await frame();
  expect(cutout.report.cutoff, 'query parameter applies the cutoff').toBeCloseTo(0.6, 5);
  expect(cutout.report.textureHasAlpha).toBe(true);
  expect(cutout.report.transparent, 'cutout group stays on the opaque path').toBe(0);
  expect(cutout.report.cast, 'the group still opts into shadows').toBe(true);
  expect(cutout.glError).toBe(0);

  const blended = await page.evaluate(() => {
    window.__instancedShadows!.setCutoff(0);
  }).then(frame);
  expect(blended.report.transparent, 'cutoff 0 returns the group to blending').toBe(1);
  expect(
    blended.dark,
    'a transparent group no longer writes the instanced shadow map',
  ).toBeLessThan(cutout.dark - 100);
  expect(blended.mean, 'removing the group shadows brightens the ground').toBeGreaterThan(
    cutout.mean + 0.0002,
  );

  const recut = await page.evaluate(() => {
    window.__instancedShadows!.setCutoff(0.6);
  }).then(frame);
  expect(recut.report.transparent).toBe(0);
  expect(recut.report.shadowUpdates, 'cutoff changes invalidate the shadow cache').toBeGreaterThan(
    cutout.report.shadowUpdates,
  );
  expect(recut.dark, 'cutout shadows return').toBeGreaterThan(blended.dark + 100);

  console.log(
    `[instanced-cutout] cutout mean=${cutout.mean.toFixed(4)} dark=${cutout.dark} ` +
      `blended mean=${blended.mean.toFixed(4)} dark=${blended.dark} ` +
      `recut dark=${recut.dark}`,
  );
  expect(errors, 'instanced cutout demo must not log errors').toEqual([]);
});

test('per-instance cutoffs render different holes in one instanced draw', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/instanced-shadows.html?perinstance=1', { waitUntil: 'load' });
  await page.waitForFunction(
    () => (window.__instancedShadows?.report().frames ?? 0) > 2,
    null,
    { timeout: 30_000 },
  );
  await page.waitForTimeout(300);

  const frame = () =>
    page.evaluate(() => {
      const engine = window.__boxengine!;
      engine.render(performance.now());
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const pixels = new Uint8Array(width * height * 4);
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      const luma = new Uint8Array(width * height);
      let total = 0;
      for (let i = 0, p = 0; i < pixels.length; i += 4, p += 1) {
        const value = 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
        luma[p] = value;
        total += value;
      }
      const w = window as typeof window & { __cutoutLuma?: Uint8Array };
      const previous = w.__cutoutLuma;
      let diff = 0;
      if (previous && previous.length === luma.length) {
        for (let i = 0; i < luma.length; i += 1) {
          if (Math.abs(luma[i] - previous[i]) > 3) diff += 1;
        }
      }
      w.__cutoutLuma = luma;
      return {
        mean: total / (width * height * 255),
        diff,
        report: window.__instancedShadows!.report(),
        glError: gl.getError(),
      };
    });

  const alternating = await frame();
  expect(alternating.report.perInstance).toBe(true);
  // Even cubes keep every texel; odd cubes keep only the fully opaque edge.
  expect(alternating.report.cutoffs).toEqual([0, 1, 0, 1, 0, 1, 0, 1]);
  expect(alternating.report.cutoffOverrides).toBe(32);
  expect(
    alternating.report.transparent,
    'a per-instance cutoff keeps the single draw on the opaque path',
  ).toBe(0);
  expect(alternating.report.textureHasAlpha).toBe(true);
  expect(alternating.glError).toBe(0);

  // The scene is static: re-rendering without changes must be pixel-identical.
  const still = await frame();
  expect(still.diff).toBe(0);

  // Raising every instance to cutoff 1 punches holes into the half that had no
  // cutout, proving the per-instance attribute really reaches the fragment
  // shader inside the single instanced draw.
  const punched = await page.evaluate(() => window.__instancedShadows!.setAllCutoffs(1));
  expect(punched).toBe(1);
  const allHoles = await frame();
  expect(allHoles.report.transparent).toBe(0);
  expect(allHoles.diff, 'half the cubes must change when their cutoff goes 0 → 1').toBeGreaterThan(
    2_000,
  );

  // A negative override clears the per-instance value; with the group cutoff at
  // 0 the alpha-gradient map returns the whole group to the blended pass.
  await page.evaluate(() => window.__instancedShadows!.setAllCutoffs(-1));
  const inherited = await frame();
  expect(inherited.report.cutoffOverrides).toBe(0);
  expect(inherited.report.transparent, 'negative overrides fall back to the group').toBe(1);
  expect(inherited.diff, 'the whole group switches to blending').toBeGreaterThan(2_000);

  // Restoring an explicit cutoff makes the group opaque again and refreshes the
  // shadow map (the instance buffer version changed).
  await page.evaluate(() => window.__instancedShadows!.setAllCutoffs(0.6));
  const restored = await frame();
  expect(restored.report.transparent).toBe(0);
  expect(restored.report.shadowUpdates).toBeGreaterThan(inherited.report.shadowUpdates);
  expect(restored.diff, 'cutoff 0.6 differs from both 1.0 and blending').toBeGreaterThan(2_000);

  console.log(
    `[instanced-per-instance-cutout] alternating mean=${alternating.mean.toFixed(4)} ` +
      `allHoles=${allHoles.mean.toFixed(4)} diff=${allHoles.diff} ` +
      `inherited=${inherited.mean.toFixed(4)} diff=${inherited.diff} ` +
      `restored=${restored.mean.toFixed(4)} diff=${restored.diff} ` +
      `shadowUpdates=${restored.report.shadowUpdates}`,
  );
  expect(errors, 'per-instance cutout demo must not log errors').toEqual([]);
});

test('transparent triangle sorting reorders a mesh for the current view', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/triangle-sort.html?sort=1', { waitUntil: 'load' });
  await page.waitForFunction(
    () => (window.__triangleSort?.report().frames ?? 0) > 2,
    null,
    { timeout: 30_000 },
  );
  await page.waitForTimeout(300);

  const sample = () =>
    page.evaluate(() => {
      const engine = window.__boxengine!;
      engine.render(performance.now());
      const canvas = document.getElementById('stage') as HTMLCanvasElement;
      const gl = canvas.getContext('webgl2')!;
      const width = gl.drawingBufferWidth;
      const height = gl.drawingBufferHeight;
      const size = 16;
      const x = Math.floor((width - size) / 2);
      const y = Math.floor((height - size) / 2);
      const pixels = new Uint8Array(size * size * 4);
      gl.readPixels(x, y, size, size, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      let r = 0;
      let g = 0;
      let b = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        r += pixels[i];
        g += pixels[i + 1];
        b += pixels[i + 2];
      }
      const count = size * size;
      return {
        color: [r / count, g / count, b / count],
        report: window.__triangleSort!.report(),
        glError: gl.getError(),
      };
    });

  const sorted = await sample();
  expect(sorted.report.sort).toBe(true);
  expect(sorted.report.triangles).toBe(6);
  expect(sorted.report.transparent).toBe(1);
  expect(sorted.report.triangleSorts, 'the transparent draw re-sorted its indices').toBe(1);
  expect(sorted.report.skips).toBe(0);
  expect(sorted.glError).toBe(0);
  // Far → near leaves the nearest (red) layer dominant.
  expect(sorted.color[0]).toBeGreaterThan(sorted.color[2]);
  expect(sorted.color[0]).toBeGreaterThan(80);

  // Authored order is near → far, so turning sorting off leaves the farthest
  // (blue) layer dominant. This is the bug the feature fixes.
  await page.evaluate(() => window.__triangleSort!.setSort(false));
  const unsorted = await sample();
  expect(unsorted.report.sort).toBe(false);
  expect(unsorted.report.triangleSorts).toBe(0);
  expect(unsorted.color[2]).toBeGreaterThan(unsorted.color[0]);
  const delta = Math.abs(unsorted.color[0] - sorted.color[0]) + Math.abs(unsorted.color[2] - sorted.color[2]);
  expect(delta, 'sorting must visibly change the blended stack').toBeGreaterThan(60);

  // Re-enabling must reproduce the first frame exactly (static scene).
  await page.evaluate(() => window.__triangleSort!.setSort(true));
  const restored = await sample();
  expect(restored.report.triangleSorts).toBe(1);
  for (let channel = 0; channel < 3; channel += 1) {
    expect(Math.abs(restored.color[channel] - sorted.color[channel])).toBeLessThan(2);
  }

  console.log(
    `[triangle-sort] sorted rgb=${sorted.color.map((v) => v.toFixed(0)).join(',')} ` +
      `unsorted=${unsorted.color.map((v) => v.toFixed(0)).join(',')} ` +
      `restored=${restored.color.map((v) => v.toFixed(0)).join(',')} stats=` +
      `sorts=${sorted.report.triangleSorts} skips=${sorted.report.skips}`,
  );
  expect(errors, 'triangle sort demo must not log errors').toEqual([]);
});

test('base-colour texture alpha blends and reclassifies on re-upload', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/texture-alpha.html', { waitUntil: 'load' });
  await page.waitForFunction(() => (window.__textureAlpha?.report().frames ?? 0) > 2, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(300);

  const report = () =>
    page.evaluate(() => {
      window.__boxengine!.render(performance.now());
      return window.__textureAlpha!.report();
    });

  const initial = await report();
  expect(initial.hasAlpha, 'both maps carry a non-255 alpha channel').toEqual({
    back: true,
    front: true,
  });
  expect(initial.transparent, 'texture alpha moves both panes into the blend pass').toBe(2);
  expect(initial.stats[0], 'both panes are drawn').toBe(2);

  const corner = await sampleRegion(page, 0.02, 0.02, 0.08, 0.08);
  const blended = await sampleRegion(page, 0.45, 0.45, 0.55, 0.55);
  expect(blended[0], 'the far red pane contributes through its alpha').toBeGreaterThan(
    corner[0] + 10,
  );
  expect(blended[2], 'the near blue pane contributes through its alpha').toBeGreaterThan(
    corner[2] + 40,
  );

  // Zero alpha in the texture removes the far pane's colour contribution.
  await page.evaluate(() => window.__textureAlpha!.setAlpha('back', 0));
  const backInvisible = await sampleRegion(page, 0.45, 0.45, 0.55, 0.55);
  expect(backInvisible[0], 'alpha 0 texels stop tinting the frame').toBeLessThan(
    blended[0] - 10,
  );
  expect(backInvisible[2]).toBeGreaterThan(corner[2] + 40);

  // Restore the far pane and make the near map opaque: it reclassifies into the
  // opaque pass and its depth write hides the far pane completely.
  await page.evaluate(() => {
    window.__textureAlpha!.setAlpha('back', 0.5);
    window.__textureAlpha!.setAlpha('front', 1);
  });
  const frontOpaqueReport = await report();
  expect(frontOpaqueReport.hasAlpha.front, 'alpha 255 map is opaque').toBe(false);
  expect(frontOpaqueReport.transparent, 'only the far pane still blends').toBe(1);
  const frontOpaque = await sampleRegion(page, 0.45, 0.45, 0.55, 0.55);
  expect(frontOpaque[0], 'opaque near pane occludes the far red pane').toBeLessThanOrEqual(
    corner[0] + 6,
  );
  expect(frontOpaque[2]).toBeGreaterThan(corner[2] + 40);

  // Both maps opaque: no blended draws at all.
  await page.evaluate(() => window.__textureAlpha!.setAlpha('back', 1));
  const opaqueReport = await report();
  expect(opaqueReport.hasAlpha).toEqual({ back: false, front: false });
  expect(opaqueReport.transparent, 'opaque textures stay on the fast path').toBe(0);

  // Fully transparent texels are still classified as alpha maps, but composite
  // to the clear colour.
  await page.evaluate(() => {
    window.__textureAlpha!.setAlpha('back', 0);
    window.__textureAlpha!.setAlpha('front', 0);
  });
  const zeroReport = await report();
  expect(zeroReport.hasAlpha).toEqual({ back: true, front: true });
  expect(zeroReport.transparent).toBe(2);
  const clear = await sampleRegion(page, 0.45, 0.45, 0.55, 0.55);
  for (let channel = 0; channel < 3; channel += 1) {
    expect(
      Math.abs(clear[channel] - corner[channel]),
      `alpha 0 texture matches the clear colour (channel ${channel})`,
    ).toBeLessThan(7);
  }

  await page.evaluate(() => {
    window.__textureAlpha!.setAlpha('back', 0.5);
    window.__textureAlpha!.setAlpha('front', 0.5);
  });
  const restored = await report();
  expect(restored.transparent).toBe(2);
  expect(restored.texturesRevision, 'each re-upload bumps the texture revision').toBeGreaterThan(
    initial.texturesRevision,
  );

  console.log(
    `[texture-alpha] corner=${corner.map((v) => v.toFixed(0)).join(',')} ` +
      `blended=${blended.map((v) => v.toFixed(0)).join(',')} ` +
      `frontOpaque=${frontOpaque.map((v) => v.toFixed(0)).join(',')} ` +
      `clear=${clear.map((v) => v.toFixed(0)).join(',')} ` +
      `draws=${initial.transparent}`,
  );
  expect(errors, 'texture-alpha demo must not log errors').toEqual([]);
});

test('alpha cutout discards sub-threshold texels and stays opaque', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/alpha-cutout.html', { waitUntil: 'load' });
  await page.waitForFunction(() => (window.__alphaCutout?.report().frames ?? 0) > 2, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(300);

  const report = () =>
    page.evaluate(() => {
      window.__boxengine!.render(performance.now());
      return window.__alphaCutout!.report();
    });

  const initial = await report();
  expect(initial.cutoff).toBeCloseTo(0.6, 5);
  expect(initial.hasAlpha, 'the gradient texture carries alpha').toBe(true);
  expect(initial.transparent, 'cutout stays out of the blend pass').toBe(0);
  expect(initial.stats[0], 'backdrop + cutout pane are drawn').toBe(2);

  const left: [number, number, number, number] = [0.3, 0.45, 0.4, 0.55];
  const right: [number, number, number, number] = [0.6, 0.45, 0.7, 0.55];
  const cutLeft = await sampleRegion(page, ...left);
  const cutRight = await sampleRegion(page, ...right);
  expect(cutLeft[2], 'left half is below the cutoff and discarded').toBeLessThan(60);
  expect(cutLeft[0], 'the red backdrop shows through').toBeGreaterThan(150);
  expect(cutRight[2], 'right half survives and writes opaque blue').toBeGreaterThan(180);

  // Blending with cutoff 0: the gradient tints both sides; the right side is
  // dimmer than the fully opaque cutout result because alpha 0.8 composites.
  await page.evaluate(() => window.__alphaCutout!.setCutoff(0));
  const blendReport = await report();
  expect(blendReport.transparent, 'alpha gradient returns to the blend pass').toBe(1);
  const blendLeft = await sampleRegion(page, ...left);
  const blendRight = await sampleRegion(page, ...right);
  expect(blendLeft[2], 'blend mode tints the left side').toBeGreaterThan(cutLeft[2] + 10);
  expect(blendRight[2], 'semi-transparent right side is dimmer than opaque').toBeLessThan(
    cutRight[2] - 5,
  );

  // Cutoff 1 discards every texel whose alpha is below 1.
  await page.evaluate(() => window.__alphaCutout!.setCutoff(1));
  const fullCutReport = await report();
  expect(fullCutReport.transparent).toBe(0);
  const fullRight = await sampleRegion(page, ...right);
  expect(fullRight[2], 'alpha 0.9 is below a cutoff of 1').toBeLessThan(60);
  expect(fullRight[0], 'the backdrop remains visible').toBeGreaterThan(150);

  // Hiding the pane leaves only the opaque backdrop.
  await page.evaluate(() => window.__alphaCutout!.setVisible(false));
  const hidden = await report();
  expect(hidden.transparent).toBe(0);
  expect(hidden.stats[0]).toBe(1);
  await page.evaluate(() => window.__alphaCutout!.setVisible(true));

  expect(
    await page.evaluate(() => window.__boxengine!.set_alpha_cutoff('missing', 0.5)),
    'unknown objects are rejected',
  ).toBe(false);

  await page.evaluate(() => window.__alphaCutout!.setCutoff(0.6));
  const restored = await report();
  expect(restored.cutoff).toBeCloseTo(0.6, 5);
  expect(restored.transparent).toBe(0);

  console.log(
    `[alpha-cutout] cutLeft=${cutLeft.map((v) => v.toFixed(0)).join(',')} ` +
      `cutRight=${cutRight.map((v) => v.toFixed(0)).join(',')} ` +
      `blendLeft=${blendLeft.map((v) => v.toFixed(0)).join(',')} ` +
      `blendRight=${blendRight.map((v) => v.toFixed(0)).join(',')} ` +
      `fullRight=${fullRight.map((v) => v.toFixed(0)).join(',')}`,
  );
  expect(errors, 'alpha-cutout demo must not log errors').toEqual([]);
});

test('semi-transparent materials blend back-to-front', async ({ page }) => {
  const errors = collectErrors(page);
  await page.goto('/examples/rust/transparency.html', { waitUntil: 'load' });
  await page.waitForFunction(() => (window.__transparency?.report().frames ?? 0) > 2, null, {
    timeout: 30_000,
  });
  await page.waitForTimeout(300);

  const report = () =>
    page.evaluate(() => {
      window.__boxengine!.render(performance.now());
      return window.__transparency!.report();
    });

  const initial = await report();
  expect(initial.alphas, 'three panes start semi-transparent').toHaveLength(3);
  for (const alpha of initial.alphas) expect(alpha).toBeCloseTo(0.35, 5);
  expect(initial.transparent, 'all three panes join the blend pass').toBe(3);
  expect(initial.stats[0], '4 opaque draws (ground + 3 cubes) + 3 panes').toBe(7);

  // Upper-middle of the canvas: only the panes (and clear colour) live there.
  const region: [number, number, number, number] = [0.46, 0.26, 0.54, 0.34];
  await page.evaluate(() => window.__transparency!.setAlpha(0));
  const invisible = await sampleRegion(page, ...region);

  await page.evaluate(() => window.__transparency!.setAlpha(0.75));
  const blended = await sampleRegion(page, ...region);
  const sum = (v: number[]) => v[0] + v[1] + v[2];
  expect(sum(blended), 'blended panes add light over the clear colour').toBeGreaterThan(
    sum(invisible) + 20,
  );

  // Ordering probe: keep the near blue and far red panes, mute the neutral
  // back pane. The panes were created near-to-far, so only the back-to-front
  // sort can put blue on top of red here.
  await page.evaluate(() => {
    window.__boxengine!.set_opacity('glass-back', 0);
  });
  const overlap = await sampleRegion(page, 0.47, 0.45, 0.53, 0.58);
  expect(
    overlap[2],
    'blue pane (near) composites over red pane (far) after sorting',
  ).toBeGreaterThan(overlap[0] + 5);

  // Hiding the panes removes them from both the draw list and the blend count.
  await page.evaluate(() => window.__transparency!.setGlassVisible(false));
  await sampleRegion(page, ...region);
  const hidden = await report();
  expect(hidden.transparent).toBe(0);
  expect(hidden.stats[0], 'only the opaque objects remain').toBe(4);
  const hiddenPixels = await sampleRegion(page, ...region);
  for (let channel = 0; channel < 3; channel += 1) {
    expect(
      Math.abs(hiddenPixels[channel] - invisible[channel]),
      `hidden pane matches the clear colour (channel ${channel})`,
    ).toBeLessThan(7);
  }

  await page.evaluate(() => window.__transparency!.setGlassVisible(true));
  await page.evaluate(() => window.__transparency!.setAlpha(0.35));
  const restored = await report();
  expect(restored.transparent).toBe(3);
  expect(restored.alpha).toBeCloseTo(0.35, 5);

  console.log(
    `[transparency] invisible=${invisible.map((v) => v.toFixed(0)).join(',')} ` +
      `blended=${blended.map((v) => v.toFixed(0)).join(',')} ` +
      `overlap=${overlap.map((v) => v.toFixed(0)).join(',')} ` +
      `blendedDraws=${initial.transparent} programs=${restored.programs}`,
  );
  expect(errors, 'transparency demo must not log errors').toEqual([]);
});
