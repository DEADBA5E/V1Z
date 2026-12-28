#pragma once

#include <cstdint>

struct GpuStage {
    uint32_t texture;
    uint32_t sampler[6];
    uint32_t colorOp, colorArg1, colorArg2, alphaOp, alphaArg1, alphaArg2;
};

struct GpuDraw {
    uint32_t target, targetWidth, targetHeight, targetOpaque;
    float viewport[4];
    uint32_t topology, fvf, stride, vertexCount;
    uint32_t indexCount, shader;
    uint32_t blendEnable, srcBlend, dstBlend, blendOp;
    uint32_t colorWrite, tfactor;
    uint32_t inputLocation[4];
    uint32_t declCount;
    float matrix[16];
    GpuStage stages[16];
    const uint8_t *vertices;
    const uint32_t *indices;
    const float *constants;
    const void *decl;
};

extern "C" {
void md_gpu_texture(void *ctx, uint32_t id, int width, int height, int depth, int levels, int format, int renderTarget, int autoMips);
void md_gpu_upload(void *ctx, uint32_t id, int level, const void *data, int bytesPerRow, int width, int height, int depth);
void md_gpu_release_texture(void *ctx, uint32_t id);
int md_gpu_shader(void *ctx, uint32_t id, const void *spirv, int size, const uint32_t *inputLocation);
void md_gpu_release_shader(void *ctx, uint32_t id);
void md_gpu_clear(void *ctx, uint32_t id, uint32_t color);
void md_gpu_draw(void *ctx, const GpuDraw *draw);
void md_gpu_present(void *ctx);
int md_gpu_pending(void *ctx);
}

class Backend;
Backend *bridge_backend();
void bridge_set_context(void *ctx);
int bridge_shaders_pending();
