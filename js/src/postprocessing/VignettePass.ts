/**
 * Vignette Post-Processing Effect
 */

export class VignettePass {
    private gl: WebGL2RenderingContext;
    private program: WebGLProgram | null = null;
    private vignetteColor: Float32Array = new Float32Array([0, 0, 0]);
    private vignetteStart: number = 0.4;
    private vignetteEnd: number = 1.0;
    private enabled: boolean = true;

    private vertexShaderSource = `#version 300 es
    in vec2 a_position;
    in vec2 a_texCoord;
    out vec2 v_texCoord;
    
    void main() {
        gl_Position = vec4(a_position, 0.0, 1.0);
        v_texCoord = a_texCoord;
    }`;

    private fragmentShaderSource = `#version 300 es
    precision highp float;
    
    uniform sampler2D u_texture;
    uniform vec3 u_vignetteColor;
    uniform float u_start;
    uniform float u_end;
    uniform bool u_enabled;
    
    in vec2 v_texCoord;
    out vec4 fragColor;
    
    void main() {
        vec4 color = texture(u_texture, v_texCoord);
        
        if (u_enabled) {
            vec2 center = vec2(0.5, 0.5);
            float dist = distance(v_texCoord, center);
            float vignette = smoothstep(u_start, u_end, dist);
            color.rgb = mix(color.rgb, u_vignetteColor, vignette);
        }
        
        fragColor = color;
    }`;

    constructor(gl: WebGL2RenderingContext) {
        this.gl = gl;
        this.init();
    }

    private init(): void {
        const vs = this.compileShader(this.gl.VERTEX_SHADER, this.vertexShaderSource);
        const fs = this.compileShader(this.gl.FRAGMENT_SHADER, this.fragmentShaderSource);
        
        if (!vs || !fs) return;
        
        this.program = this.gl.createProgram()!;
        this.gl.attachShader(this.program, vs);
        this.gl.attachShader(this.program, fs);
        this.gl.linkProgram(this.program);
        
        if (!this.gl.getProgramParameter(this.program, this.gl.LINK_STATUS)) {
            console.error('Vignette shader link error');
            return;
        }
        
        this.gl.deleteShader(vs);
        this.gl.deleteShader(fs);
    }

    private compileShader(type: number, source: string): WebGLShader | null {
        const shader = this.gl.createShader(type);
        if (!shader) return null;
        
        this.gl.shaderSource(shader, source);
        this.gl.compileShader(shader);
        
        if (!this.gl.getShaderParameter(shader, this.gl.COMPILE_STATUS)) {
            console.error('Shader compile error:', this.gl.getShaderInfoLog(shader));
            this.gl.deleteShader(shader);
            return null;
        }
        
        return shader;
    }

    render(inputTexture: WebGLTexture, outputFramebuffer: WebGLFramebuffer | null): void {
        if (!this.program || !this.enabled) return;
        
        this.gl.useProgram(this.program);
        
        // Bind input texture
        this.gl.activeTexture(this.gl.TEXTURE0);
        this.gl.bindTexture(this.gl.TEXTURE_2D, inputTexture);
        this.gl.uniform1i(this.gl.getUniformLocation(this.program, 'u_texture'), 0);
        
        // Set uniforms
        this.gl.uniform3fv(this.gl.getUniformLocation(this.program, 'u_vignetteColor'), this.vignetteColor);
        this.gl.uniform1f(this.gl.getUniformLocation(this.program, 'u_start'), this.vignetteStart);
        this.gl.uniform1f(this.gl.getUniformLocation(this.program, 'u_end'), this.vignetteEnd);
        
        // Render to output
        this.gl.bindFramebuffer(this.gl.FRAMEBUFFER, outputFramebuffer);
        this.gl.drawArrays(this.gl.TRIANGLE_STRIP, 0, 4);
    }

    setVignetteColor(r: number, g: number, b: number): void {
        this.vignetteColor[0] = r;
        this.vignetteColor[1] = g;
        this.vignetteColor[2] = b;
    }

    setVignetteRange(start: number, end: number): void {
        this.vignetteStart = start;
        this.vignetteEnd = end;
    }

    setEnabled(enabled: boolean): void {
        this.enabled = enabled;
    }
}
