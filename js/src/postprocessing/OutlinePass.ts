/**
 * Outline Post-Processing Effect - Highlight objects with outlines
 */

export class OutlinePass {
    private gl: WebGL2RenderingContext;
    private program: WebGLProgram | null = null;
    private outlineColor: Float32Array = new Float32Array([1, 1, 0]);
    private outlineWidth: number = 2.0;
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
    uniform sampler2D u_depth;
    uniform vec3 u_outlineColor;
    uniform float u_outlineWidth;
    uniform vec2 u_texelSize;
    uniform bool u_enabled;
    
    in vec2 v_texCoord;
    out vec4 fragColor;
    
    float getDepth(vec2 uv) {
        return texture(u_depth, uv).r;
    }
    
    void main() {
        vec4 color = texture(u_texture, v_texCoord);
        
        if (u_enabled) {
            float centerDepth = getDepth(v_texCoord);
            
            float maxDepthDiff = 0.0;
            vec2 offset = u_texelSize * u_outlineWidth;
            
            // Sample周围像素的深度
            for (int x = -1; x <= 1; x++) {
                for (int y = -1; y <= 1; y++) {
                    if (x == 0 && y == 0) continue;
                    
                    vec2 uv = v_texCoord + vec2(float(x), float(y)) * offset;
                    float depth = getDepth(uv);
                    float depthDiff = abs(centerDepth - depth);
                    maxDepthDiff = max(maxDepthDiff, depthDiff);
                }
            }
            
            // 如果深度差异大，说明是边缘
            if (maxDepthDiff > 0.001) {
                color.rgb = mix(color.rgb, u_outlineColor, 0.8);
            }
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
            console.error('Outline shader link error');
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

    render(colorTexture: WebGLTexture, depthTexture: WebGLTexture, outputFramebuffer: WebGLFramebuffer | null): void {
        if (!this.program || !this.enabled) return;
        
        this.gl.useProgram(this.program);
        
        // Bind textures
        this.gl.activeTexture(this.gl.TEXTURE0);
        this.gl.bindTexture(this.gl.TEXTURE_2D, colorTexture);
        this.gl.uniform1i(this.gl.getUniformLocation(this.program, 'u_texture'), 0);
        
        this.gl.activeTexture(this.gl.TEXTURE1);
        this.gl.bindTexture(this.gl.TEXTURE_2D, depthTexture);
        this.gl.uniform1i(this.gl.getUniformLocation(this.program, 'u_depth'), 1);
        
        // Set uniforms
        this.gl.uniform3fv(this.gl.getUniformLocation(this.program, 'u_outlineColor'), this.outlineColor);
        this.gl.uniform1f(this.gl.getUniformLocation(this.program, 'u_outlineWidth'), this.outlineWidth);
        this.gl.uniform2f(this.gl.getUniformLocation(this.program, 'u_texelSize'), 
            1.0 / this.gl.canvas.width, 1.0 / this.gl.canvas.height);
        
        // Render to output
        this.gl.bindFramebuffer(this.gl.FRAMEBUFFER, outputFramebuffer);
        this.gl.drawArrays(this.gl.TRIANGLE_STRIP, 0, 4);
    }

    setOutlineColor(r: number, g: number, b: number): void {
        this.outlineColor[0] = r;
        this.outlineColor[1] = g;
        this.outlineColor[2] = b;
    }

    setOutlineWidth(width: number): void {
        this.outlineWidth = width;
    }

    setEnabled(enabled: boolean): void {
        this.enabled = enabled;
    }
}
