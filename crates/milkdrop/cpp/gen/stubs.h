#pragma once
#include <d3d9.h>
void d3d9_unhandled(const char *method);
class StubIDirect3D9 : public IDirect3D9 {
public:
    HRESULT STDMETHODCALLTYPE RegisterSoftwareDevice(void*  a0) override { d3d9_unhandled("D3D9::RegisterSoftwareDevice"); return D3DERR_INVALIDCALL; }
    UINT STDMETHODCALLTYPE GetAdapterCount() override { d3d9_unhandled("D3D9::GetAdapterCount"); return (UINT)0; }
    HRESULT STDMETHODCALLTYPE GetAdapterIdentifier(UINT  a0, DWORD  a1, D3DADAPTER_IDENTIFIER9*  a2) override { d3d9_unhandled("D3D9::GetAdapterIdentifier"); return D3DERR_INVALIDCALL; }
    UINT STDMETHODCALLTYPE GetAdapterModeCount(UINT  a0, D3DFORMAT  a1) override { d3d9_unhandled("D3D9::GetAdapterModeCount"); return (UINT)0; }
    HRESULT STDMETHODCALLTYPE EnumAdapterModes(UINT  a0, D3DFORMAT  a1, UINT  a2, D3DDISPLAYMODE*  a3) override { d3d9_unhandled("D3D9::EnumAdapterModes"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetAdapterDisplayMode(UINT  a0, D3DDISPLAYMODE*  a1) override { d3d9_unhandled("D3D9::GetAdapterDisplayMode"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE CheckDeviceType(UINT  a0, D3DDEVTYPE  a1, D3DFORMAT  a2, D3DFORMAT  a3, WINBOOL  a4) override { d3d9_unhandled("D3D9::CheckDeviceType"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE CheckDeviceFormat(UINT  a0, D3DDEVTYPE  a1, D3DFORMAT  a2, DWORD  a3, D3DRESOURCETYPE  a4, D3DFORMAT  a5) override { d3d9_unhandled("D3D9::CheckDeviceFormat"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE CheckDeviceMultiSampleType(UINT  a0, D3DDEVTYPE  a1, D3DFORMAT  a2, WINBOOL  a3, D3DMULTISAMPLE_TYPE  a4, DWORD*  a5) override { d3d9_unhandled("D3D9::CheckDeviceMultiSampleType"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE CheckDepthStencilMatch(UINT  a0, D3DDEVTYPE  a1, D3DFORMAT  a2, D3DFORMAT  a3, D3DFORMAT  a4) override { d3d9_unhandled("D3D9::CheckDepthStencilMatch"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE CheckDeviceFormatConversion(UINT  a0, D3DDEVTYPE  a1, D3DFORMAT  a2, D3DFORMAT  a3) override { d3d9_unhandled("D3D9::CheckDeviceFormatConversion"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetDeviceCaps(UINT  a0, D3DDEVTYPE  a1, D3DCAPS9*  a2) override { d3d9_unhandled("D3D9::GetDeviceCaps"); return D3DERR_INVALIDCALL; }
    HMONITOR STDMETHODCALLTYPE GetAdapterMonitor(UINT  a0) override { d3d9_unhandled("D3D9::GetAdapterMonitor"); return (HMONITOR)0; }
    HRESULT STDMETHODCALLTYPE CreateDevice(UINT  a0, D3DDEVTYPE  a1, HWND  a2, DWORD  a3, D3DPRESENT_PARAMETERS*  a4, struct IDirect3DDevice9**  a5) override { d3d9_unhandled("D3D9::CreateDevice"); return D3DERR_INVALIDCALL; }
};
class StubIDirect3DDevice9 : public IDirect3DDevice9 {
public:
    HRESULT STDMETHODCALLTYPE TestCooperativeLevel() override { d3d9_unhandled("Device9::TestCooperativeLevel"); return D3DERR_INVALIDCALL; }
    UINT STDMETHODCALLTYPE GetAvailableTextureMem() override { d3d9_unhandled("Device9::GetAvailableTextureMem"); return (UINT)0; }
    HRESULT STDMETHODCALLTYPE EvictManagedResources() override { d3d9_unhandled("Device9::EvictManagedResources"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetDirect3D(IDirect3D9**  a0) override { d3d9_unhandled("Device9::GetDirect3D"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetDeviceCaps(D3DCAPS9*  a0) override { d3d9_unhandled("Device9::GetDeviceCaps"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetDisplayMode(UINT  a0, D3DDISPLAYMODE*  a1) override { d3d9_unhandled("Device9::GetDisplayMode"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetCreationParameters(D3DDEVICE_CREATION_PARAMETERS * a0) override { d3d9_unhandled("Device9::GetCreationParameters"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetCursorProperties(UINT  a0, UINT  a1, IDirect3DSurface9*  a2) override { d3d9_unhandled("Device9::SetCursorProperties"); return D3DERR_INVALIDCALL; }
    void STDMETHODCALLTYPE SetCursorPosition(int  a0, int  a1, DWORD  a2) override { d3d9_unhandled("Device9::SetCursorPosition"); return; }
    WINBOOL STDMETHODCALLTYPE ShowCursor(WINBOOL  a0) override { d3d9_unhandled("Device9::ShowCursor"); return (WINBOOL)0; }
    HRESULT STDMETHODCALLTYPE CreateAdditionalSwapChain(D3DPRESENT_PARAMETERS*  a0, IDirect3DSwapChain9**  a1) override { d3d9_unhandled("Device9::CreateAdditionalSwapChain"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetSwapChain(UINT  a0, IDirect3DSwapChain9**  a1) override { d3d9_unhandled("Device9::GetSwapChain"); return D3DERR_INVALIDCALL; }
    UINT STDMETHODCALLTYPE GetNumberOfSwapChains() override { d3d9_unhandled("Device9::GetNumberOfSwapChains"); return (UINT)0; }
    HRESULT STDMETHODCALLTYPE Reset(D3DPRESENT_PARAMETERS*  a0) override { d3d9_unhandled("Device9::Reset"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE Present(const RECT * a0, const RECT * a1, HWND  a2, const RGNDATA * a3) override { d3d9_unhandled("Device9::Present"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetBackBuffer(UINT  a0, UINT  a1, D3DBACKBUFFER_TYPE  a2, IDirect3DSurface9**  a3) override { d3d9_unhandled("Device9::GetBackBuffer"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetRasterStatus(UINT  a0, D3DRASTER_STATUS*  a1) override { d3d9_unhandled("Device9::GetRasterStatus"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetDialogBoxMode(WINBOOL  a0) override { d3d9_unhandled("Device9::SetDialogBoxMode"); return D3DERR_INVALIDCALL; }
    void STDMETHODCALLTYPE SetGammaRamp(UINT  a0, DWORD  a1, const D3DGAMMARAMP * a2) override { d3d9_unhandled("Device9::SetGammaRamp"); return; }
    void STDMETHODCALLTYPE GetGammaRamp(UINT  a0, D3DGAMMARAMP*  a1) override { d3d9_unhandled("Device9::GetGammaRamp"); return; }
    HRESULT STDMETHODCALLTYPE CreateTexture(UINT  a0, UINT  a1, UINT  a2, DWORD  a3, D3DFORMAT  a4, D3DPOOL  a5, IDirect3DTexture9**  a6, HANDLE*  a7) override { d3d9_unhandled("Device9::CreateTexture"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE CreateVolumeTexture(UINT  a0, UINT  a1, UINT  a2, UINT  a3, DWORD  a4, D3DFORMAT  a5, D3DPOOL  a6, IDirect3DVolumeTexture9**  a7, HANDLE*  a8) override { d3d9_unhandled("Device9::CreateVolumeTexture"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE CreateCubeTexture(UINT  a0, UINT  a1, DWORD  a2, D3DFORMAT  a3, D3DPOOL  a4, IDirect3DCubeTexture9**  a5, HANDLE*  a6) override { d3d9_unhandled("Device9::CreateCubeTexture"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE CreateVertexBuffer(UINT  a0, DWORD  a1, DWORD  a2, D3DPOOL  a3, IDirect3DVertexBuffer9**  a4, HANDLE*  a5) override { d3d9_unhandled("Device9::CreateVertexBuffer"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE CreateIndexBuffer(UINT  a0, DWORD  a1, D3DFORMAT  a2, D3DPOOL  a3, IDirect3DIndexBuffer9**  a4, HANDLE*  a5) override { d3d9_unhandled("Device9::CreateIndexBuffer"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE CreateRenderTarget(UINT  a0, UINT  a1, D3DFORMAT  a2, D3DMULTISAMPLE_TYPE  a3, DWORD  a4, WINBOOL  a5, IDirect3DSurface9**  a6, HANDLE*  a7) override { d3d9_unhandled("Device9::CreateRenderTarget"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE CreateDepthStencilSurface(UINT  a0, UINT  a1, D3DFORMAT  a2, D3DMULTISAMPLE_TYPE  a3, DWORD  a4, WINBOOL  a5, IDirect3DSurface9**  a6, HANDLE*  a7) override { d3d9_unhandled("Device9::CreateDepthStencilSurface"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE UpdateSurface(IDirect3DSurface9 * a0, const RECT * a1, IDirect3DSurface9 * a2, const POINT * a3) override { d3d9_unhandled("Device9::UpdateSurface"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE UpdateTexture(IDirect3DBaseTexture9*  a0, IDirect3DBaseTexture9*  a1) override { d3d9_unhandled("Device9::UpdateTexture"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetRenderTargetData(IDirect3DSurface9*  a0, IDirect3DSurface9*  a1) override { d3d9_unhandled("Device9::GetRenderTargetData"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetFrontBufferData(UINT  a0, IDirect3DSurface9*  a1) override { d3d9_unhandled("Device9::GetFrontBufferData"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE StretchRect(IDirect3DSurface9 * a0, const RECT * a1, IDirect3DSurface9 * a2, const RECT * a3, D3DTEXTUREFILTERTYPE  a4) override { d3d9_unhandled("Device9::StretchRect"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE ColorFill(IDirect3DSurface9 * a0, const RECT * a1, D3DCOLOR  a2) override { d3d9_unhandled("Device9::ColorFill"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE CreateOffscreenPlainSurface(UINT  a0, UINT  a1, D3DFORMAT  a2, D3DPOOL  a3, IDirect3DSurface9**  a4, HANDLE*  a5) override { d3d9_unhandled("Device9::CreateOffscreenPlainSurface"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetRenderTarget(DWORD  a0, IDirect3DSurface9*  a1) override { d3d9_unhandled("Device9::SetRenderTarget"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetRenderTarget(DWORD  a0, IDirect3DSurface9**  a1) override { d3d9_unhandled("Device9::GetRenderTarget"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetDepthStencilSurface(IDirect3DSurface9*  a0) override { d3d9_unhandled("Device9::SetDepthStencilSurface"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetDepthStencilSurface(IDirect3DSurface9**  a0) override { d3d9_unhandled("Device9::GetDepthStencilSurface"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE BeginScene() override { d3d9_unhandled("Device9::BeginScene"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE EndScene() override { d3d9_unhandled("Device9::EndScene"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE Clear(DWORD  a0, const D3DRECT * a1, DWORD  a2, D3DCOLOR  a3, float  a4, DWORD  a5) override { d3d9_unhandled("Device9::Clear"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetTransform(D3DTRANSFORMSTATETYPE  a0, const D3DMATRIX * a1) override { d3d9_unhandled("Device9::SetTransform"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetTransform(D3DTRANSFORMSTATETYPE  a0, D3DMATRIX*  a1) override { d3d9_unhandled("Device9::GetTransform"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE MultiplyTransform(D3DTRANSFORMSTATETYPE  a0, const D3DMATRIX * a1) override { d3d9_unhandled("Device9::MultiplyTransform"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetViewport(const D3DVIEWPORT9 * a0) override { d3d9_unhandled("Device9::SetViewport"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetViewport(D3DVIEWPORT9*  a0) override { d3d9_unhandled("Device9::GetViewport"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetMaterial(const D3DMATERIAL9 * a0) override { d3d9_unhandled("Device9::SetMaterial"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetMaterial(D3DMATERIAL9*  a0) override { d3d9_unhandled("Device9::GetMaterial"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetLight(DWORD  a0, const D3DLIGHT9 * a1) override { d3d9_unhandled("Device9::SetLight"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetLight(DWORD  a0, D3DLIGHT9* a1) override { d3d9_unhandled("Device9::GetLight"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE LightEnable(DWORD  a0, WINBOOL  a1) override { d3d9_unhandled("Device9::LightEnable"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetLightEnable(DWORD  a0, WINBOOL*  a1) override { d3d9_unhandled("Device9::GetLightEnable"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetClipPlane(DWORD  a0, const float * a1) override { d3d9_unhandled("Device9::SetClipPlane"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetClipPlane(DWORD  a0, float*  a1) override { d3d9_unhandled("Device9::GetClipPlane"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetRenderState(D3DRENDERSTATETYPE  a0, DWORD  a1) override { d3d9_unhandled("Device9::SetRenderState"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetRenderState(D3DRENDERSTATETYPE  a0, DWORD*  a1) override { d3d9_unhandled("Device9::GetRenderState"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE CreateStateBlock(D3DSTATEBLOCKTYPE  a0, IDirect3DStateBlock9**  a1) override { d3d9_unhandled("Device9::CreateStateBlock"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE BeginStateBlock() override { d3d9_unhandled("Device9::BeginStateBlock"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE EndStateBlock(IDirect3DStateBlock9**  a0) override { d3d9_unhandled("Device9::EndStateBlock"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetClipStatus(const D3DCLIPSTATUS9 * a0) override { d3d9_unhandled("Device9::SetClipStatus"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetClipStatus(D3DCLIPSTATUS9*  a0) override { d3d9_unhandled("Device9::GetClipStatus"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetTexture(DWORD  a0, IDirect3DBaseTexture9**  a1) override { d3d9_unhandled("Device9::GetTexture"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetTexture(DWORD  a0, IDirect3DBaseTexture9*  a1) override { d3d9_unhandled("Device9::SetTexture"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetTextureStageState(DWORD  a0, D3DTEXTURESTAGESTATETYPE  a1, DWORD*  a2) override { d3d9_unhandled("Device9::GetTextureStageState"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetTextureStageState(DWORD  a0, D3DTEXTURESTAGESTATETYPE  a1, DWORD  a2) override { d3d9_unhandled("Device9::SetTextureStageState"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetSamplerState(DWORD  a0, D3DSAMPLERSTATETYPE  a1, DWORD*  a2) override { d3d9_unhandled("Device9::GetSamplerState"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetSamplerState(DWORD  a0, D3DSAMPLERSTATETYPE  a1, DWORD  a2) override { d3d9_unhandled("Device9::SetSamplerState"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE ValidateDevice(DWORD*  a0) override { d3d9_unhandled("Device9::ValidateDevice"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetPaletteEntries(UINT  a0, const PALETTEENTRY * a1) override { d3d9_unhandled("Device9::SetPaletteEntries"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetPaletteEntries(UINT  a0, PALETTEENTRY*  a1) override { d3d9_unhandled("Device9::GetPaletteEntries"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetCurrentTexturePalette(UINT  a0) override { d3d9_unhandled("Device9::SetCurrentTexturePalette"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetCurrentTexturePalette(UINT * a0) override { d3d9_unhandled("Device9::GetCurrentTexturePalette"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetScissorRect(const RECT * a0) override { d3d9_unhandled("Device9::SetScissorRect"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetScissorRect(RECT*  a0) override { d3d9_unhandled("Device9::GetScissorRect"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetSoftwareVertexProcessing(WINBOOL  a0) override { d3d9_unhandled("Device9::SetSoftwareVertexProcessing"); return D3DERR_INVALIDCALL; }
    WINBOOL STDMETHODCALLTYPE GetSoftwareVertexProcessing() override { d3d9_unhandled("Device9::GetSoftwareVertexProcessing"); return (WINBOOL)0; }
    HRESULT STDMETHODCALLTYPE SetNPatchMode(float  a0) override { d3d9_unhandled("Device9::SetNPatchMode"); return D3DERR_INVALIDCALL; }
    float STDMETHODCALLTYPE GetNPatchMode() override { d3d9_unhandled("Device9::GetNPatchMode"); return (float)0; }
    HRESULT STDMETHODCALLTYPE DrawPrimitive(D3DPRIMITIVETYPE  a0, UINT  a1, UINT  a2) override { d3d9_unhandled("Device9::DrawPrimitive"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE DrawIndexedPrimitive(D3DPRIMITIVETYPE a0, INT  a1, UINT  a2, UINT  a3, UINT  a4, UINT  a5) override { d3d9_unhandled("Device9::DrawIndexedPrimitive"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE DrawPrimitiveUP(D3DPRIMITIVETYPE  a0, UINT  a1, const void * a2, UINT  a3) override { d3d9_unhandled("Device9::DrawPrimitiveUP"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE DrawIndexedPrimitiveUP(D3DPRIMITIVETYPE  a0, UINT  a1, UINT  a2, UINT  a3, const void * a4, D3DFORMAT  a5, const void * a6, UINT  a7) override { d3d9_unhandled("Device9::DrawIndexedPrimitiveUP"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE ProcessVertices(UINT  a0, UINT  a1, UINT  a2, IDirect3DVertexBuffer9*  a3, IDirect3DVertexDeclaration9*  a4, DWORD  a5) override { d3d9_unhandled("Device9::ProcessVertices"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE CreateVertexDeclaration(const D3DVERTEXELEMENT9 * a0, IDirect3DVertexDeclaration9 ** a1) override { d3d9_unhandled("Device9::CreateVertexDeclaration"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetVertexDeclaration(IDirect3DVertexDeclaration9*  a0) override { d3d9_unhandled("Device9::SetVertexDeclaration"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetVertexDeclaration(IDirect3DVertexDeclaration9**  a0) override { d3d9_unhandled("Device9::GetVertexDeclaration"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetFVF(DWORD  a0) override { d3d9_unhandled("Device9::SetFVF"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetFVF(DWORD*  a0) override { d3d9_unhandled("Device9::GetFVF"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE CreateVertexShader(const DWORD * a0, IDirect3DVertexShader9 ** a1) override { d3d9_unhandled("Device9::CreateVertexShader"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetVertexShader(IDirect3DVertexShader9*  a0) override { d3d9_unhandled("Device9::SetVertexShader"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetVertexShader(IDirect3DVertexShader9**  a0) override { d3d9_unhandled("Device9::GetVertexShader"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetVertexShaderConstantF(UINT  a0, const float * a1, UINT  a2) override { d3d9_unhandled("Device9::SetVertexShaderConstantF"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetVertexShaderConstantF(UINT  a0, float*  a1, UINT  a2) override { d3d9_unhandled("Device9::GetVertexShaderConstantF"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetVertexShaderConstantI(UINT  a0, const int * a1, UINT  a2) override { d3d9_unhandled("Device9::SetVertexShaderConstantI"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetVertexShaderConstantI(UINT  a0, int*  a1, UINT  a2) override { d3d9_unhandled("Device9::GetVertexShaderConstantI"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetVertexShaderConstantB(UINT  a0, const WINBOOL * a1, UINT  a2) override { d3d9_unhandled("Device9::SetVertexShaderConstantB"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetVertexShaderConstantB(UINT  a0, WINBOOL*  a1, UINT  a2) override { d3d9_unhandled("Device9::GetVertexShaderConstantB"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetStreamSource(UINT  a0, IDirect3DVertexBuffer9*  a1, UINT  a2, UINT  a3) override { d3d9_unhandled("Device9::SetStreamSource"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetStreamSource(UINT  a0, IDirect3DVertexBuffer9**  a1, UINT*  a2, UINT*  a3) override { d3d9_unhandled("Device9::GetStreamSource"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetStreamSourceFreq(UINT  a0, UINT  a1) override { d3d9_unhandled("Device9::SetStreamSourceFreq"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetStreamSourceFreq(UINT  a0, UINT*  a1) override { d3d9_unhandled("Device9::GetStreamSourceFreq"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetIndices(IDirect3DIndexBuffer9*  a0) override { d3d9_unhandled("Device9::SetIndices"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetIndices(IDirect3DIndexBuffer9**  a0) override { d3d9_unhandled("Device9::GetIndices"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE CreatePixelShader(const DWORD * a0, IDirect3DPixelShader9 ** a1) override { d3d9_unhandled("Device9::CreatePixelShader"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetPixelShader(IDirect3DPixelShader9*  a0) override { d3d9_unhandled("Device9::SetPixelShader"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetPixelShader(IDirect3DPixelShader9**  a0) override { d3d9_unhandled("Device9::GetPixelShader"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetPixelShaderConstantF(UINT  a0, const float * a1, UINT  a2) override { d3d9_unhandled("Device9::SetPixelShaderConstantF"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetPixelShaderConstantF(UINT  a0, float*  a1, UINT  a2) override { d3d9_unhandled("Device9::GetPixelShaderConstantF"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetPixelShaderConstantI(UINT  a0, const int * a1, UINT  a2) override { d3d9_unhandled("Device9::SetPixelShaderConstantI"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetPixelShaderConstantI(UINT  a0, int*  a1, UINT  a2) override { d3d9_unhandled("Device9::GetPixelShaderConstantI"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetPixelShaderConstantB(UINT  a0, const WINBOOL * a1, UINT  a2) override { d3d9_unhandled("Device9::SetPixelShaderConstantB"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetPixelShaderConstantB(UINT  a0, WINBOOL*  a1, UINT  a2) override { d3d9_unhandled("Device9::GetPixelShaderConstantB"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE DrawRectPatch(UINT  a0, const float * a1, const D3DRECTPATCH_INFO * a2) override { d3d9_unhandled("Device9::DrawRectPatch"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE DrawTriPatch(UINT  a0, const float * a1, const D3DTRIPATCH_INFO * a2) override { d3d9_unhandled("Device9::DrawTriPatch"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE DeletePatch(UINT  a0) override { d3d9_unhandled("Device9::DeletePatch"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE CreateQuery(D3DQUERYTYPE  a0, IDirect3DQuery9**  a1) override { d3d9_unhandled("Device9::CreateQuery"); return D3DERR_INVALIDCALL; }
};
class StubIDirect3DTexture9 : public IDirect3DTexture9 {
public:
    HRESULT STDMETHODCALLTYPE GetDevice(struct IDirect3DDevice9**  a0) override { d3d9_unhandled("Texture9::GetDevice"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetPrivateData(REFGUID  a0, const void * a1, DWORD  a2, DWORD  a3) override { d3d9_unhandled("Texture9::SetPrivateData"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetPrivateData(REFGUID  a0, void*  a1, DWORD*  a2) override { d3d9_unhandled("Texture9::GetPrivateData"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE FreePrivateData(REFGUID  a0) override { d3d9_unhandled("Texture9::FreePrivateData"); return D3DERR_INVALIDCALL; }
    DWORD STDMETHODCALLTYPE SetPriority(DWORD  a0) override { d3d9_unhandled("Texture9::SetPriority"); return (DWORD)0; }
    DWORD STDMETHODCALLTYPE GetPriority() override { d3d9_unhandled("Texture9::GetPriority"); return (DWORD)0; }
    void STDMETHODCALLTYPE PreLoad() override { d3d9_unhandled("Texture9::PreLoad"); return; }
    D3DRESOURCETYPE STDMETHODCALLTYPE GetType() override { d3d9_unhandled("Texture9::GetType"); return (D3DRESOURCETYPE)0; }
    DWORD STDMETHODCALLTYPE SetLOD(DWORD  a0) override { d3d9_unhandled("Texture9::SetLOD"); return (DWORD)0; }
    DWORD STDMETHODCALLTYPE GetLOD() override { d3d9_unhandled("Texture9::GetLOD"); return (DWORD)0; }
    DWORD STDMETHODCALLTYPE GetLevelCount() override { d3d9_unhandled("Texture9::GetLevelCount"); return (DWORD)0; }
    HRESULT STDMETHODCALLTYPE SetAutoGenFilterType(D3DTEXTUREFILTERTYPE  a0) override { d3d9_unhandled("Texture9::SetAutoGenFilterType"); return D3DERR_INVALIDCALL; }
    D3DTEXTUREFILTERTYPE STDMETHODCALLTYPE GetAutoGenFilterType() override { d3d9_unhandled("Texture9::GetAutoGenFilterType"); return (D3DTEXTUREFILTERTYPE)0; }
    void STDMETHODCALLTYPE GenerateMipSubLevels() override { d3d9_unhandled("Texture9::GenerateMipSubLevels"); return; }
    HRESULT STDMETHODCALLTYPE GetLevelDesc(UINT  a0, D3DSURFACE_DESC*  a1) override { d3d9_unhandled("Texture9::GetLevelDesc"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetSurfaceLevel(UINT  a0, IDirect3DSurface9**  a1) override { d3d9_unhandled("Texture9::GetSurfaceLevel"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE LockRect(UINT  a0, D3DLOCKED_RECT * a1, const RECT * a2, DWORD  a3) override { d3d9_unhandled("Texture9::LockRect"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE UnlockRect(UINT  a0) override { d3d9_unhandled("Texture9::UnlockRect"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE AddDirtyRect(const RECT * a0) override { d3d9_unhandled("Texture9::AddDirtyRect"); return D3DERR_INVALIDCALL; }
};
class StubIDirect3DSurface9 : public IDirect3DSurface9 {
public:
    HRESULT STDMETHODCALLTYPE GetDevice(struct IDirect3DDevice9**  a0) override { d3d9_unhandled("Surface9::GetDevice"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetPrivateData(REFGUID  a0, const void * a1, DWORD  a2, DWORD  a3) override { d3d9_unhandled("Surface9::SetPrivateData"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetPrivateData(REFGUID  a0, void*  a1, DWORD*  a2) override { d3d9_unhandled("Surface9::GetPrivateData"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE FreePrivateData(REFGUID  a0) override { d3d9_unhandled("Surface9::FreePrivateData"); return D3DERR_INVALIDCALL; }
    DWORD STDMETHODCALLTYPE SetPriority(DWORD  a0) override { d3d9_unhandled("Surface9::SetPriority"); return (DWORD)0; }
    DWORD STDMETHODCALLTYPE GetPriority() override { d3d9_unhandled("Surface9::GetPriority"); return (DWORD)0; }
    void STDMETHODCALLTYPE PreLoad() override { d3d9_unhandled("Surface9::PreLoad"); return; }
    D3DRESOURCETYPE STDMETHODCALLTYPE GetType() override { d3d9_unhandled("Surface9::GetType"); return (D3DRESOURCETYPE)0; }
    HRESULT STDMETHODCALLTYPE GetContainer(REFIID  a0, void**  a1) override { d3d9_unhandled("Surface9::GetContainer"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetDesc(D3DSURFACE_DESC*  a0) override { d3d9_unhandled("Surface9::GetDesc"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE LockRect(D3DLOCKED_RECT * a0, const RECT * a1, DWORD  a2) override { d3d9_unhandled("Surface9::LockRect"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE UnlockRect() override { d3d9_unhandled("Surface9::UnlockRect"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetDC(HDC*  a0) override { d3d9_unhandled("Surface9::GetDC"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE ReleaseDC(HDC  a0) override { d3d9_unhandled("Surface9::ReleaseDC"); return D3DERR_INVALIDCALL; }
};
class StubIDirect3DVolumeTexture9 : public IDirect3DVolumeTexture9 {
public:
    HRESULT STDMETHODCALLTYPE GetDevice(struct IDirect3DDevice9**  a0) override { d3d9_unhandled("VolumeTexture9::GetDevice"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE SetPrivateData(REFGUID  a0, const void * a1, DWORD  a2, DWORD  a3) override { d3d9_unhandled("VolumeTexture9::SetPrivateData"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetPrivateData(REFGUID  a0, void*  a1, DWORD*  a2) override { d3d9_unhandled("VolumeTexture9::GetPrivateData"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE FreePrivateData(REFGUID  a0) override { d3d9_unhandled("VolumeTexture9::FreePrivateData"); return D3DERR_INVALIDCALL; }
    DWORD STDMETHODCALLTYPE SetPriority(DWORD  a0) override { d3d9_unhandled("VolumeTexture9::SetPriority"); return (DWORD)0; }
    DWORD STDMETHODCALLTYPE GetPriority() override { d3d9_unhandled("VolumeTexture9::GetPriority"); return (DWORD)0; }
    void STDMETHODCALLTYPE PreLoad() override { d3d9_unhandled("VolumeTexture9::PreLoad"); return; }
    D3DRESOURCETYPE STDMETHODCALLTYPE GetType() override { d3d9_unhandled("VolumeTexture9::GetType"); return (D3DRESOURCETYPE)0; }
    DWORD STDMETHODCALLTYPE SetLOD(DWORD  a0) override { d3d9_unhandled("VolumeTexture9::SetLOD"); return (DWORD)0; }
    DWORD STDMETHODCALLTYPE GetLOD() override { d3d9_unhandled("VolumeTexture9::GetLOD"); return (DWORD)0; }
    DWORD STDMETHODCALLTYPE GetLevelCount() override { d3d9_unhandled("VolumeTexture9::GetLevelCount"); return (DWORD)0; }
    HRESULT STDMETHODCALLTYPE SetAutoGenFilterType(D3DTEXTUREFILTERTYPE  a0) override { d3d9_unhandled("VolumeTexture9::SetAutoGenFilterType"); return D3DERR_INVALIDCALL; }
    D3DTEXTUREFILTERTYPE STDMETHODCALLTYPE GetAutoGenFilterType() override { d3d9_unhandled("VolumeTexture9::GetAutoGenFilterType"); return (D3DTEXTUREFILTERTYPE)0; }
    void STDMETHODCALLTYPE GenerateMipSubLevels() override { d3d9_unhandled("VolumeTexture9::GenerateMipSubLevels"); return; }
    HRESULT STDMETHODCALLTYPE GetLevelDesc(UINT  a0, D3DVOLUME_DESC * a1) override { d3d9_unhandled("VolumeTexture9::GetLevelDesc"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetVolumeLevel(UINT  a0, IDirect3DVolume9**  a1) override { d3d9_unhandled("VolumeTexture9::GetVolumeLevel"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE LockBox(UINT  a0, D3DLOCKED_BOX * a1, const D3DBOX * a2, DWORD  a3) override { d3d9_unhandled("VolumeTexture9::LockBox"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE UnlockBox(UINT  a0) override { d3d9_unhandled("VolumeTexture9::UnlockBox"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE AddDirtyBox(const D3DBOX * a0) override { d3d9_unhandled("VolumeTexture9::AddDirtyBox"); return D3DERR_INVALIDCALL; }
};
class StubIDirect3DVertexDeclaration9 : public IDirect3DVertexDeclaration9 {
public:
    HRESULT STDMETHODCALLTYPE GetDevice(struct IDirect3DDevice9**  a0) override { d3d9_unhandled("VertexDeclaration9::GetDevice"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetDeclaration(D3DVERTEXELEMENT9* a0, UINT*  a1) override { d3d9_unhandled("VertexDeclaration9::GetDeclaration"); return D3DERR_INVALIDCALL; }
};
class StubIDirect3DVertexShader9 : public IDirect3DVertexShader9 {
public:
    HRESULT STDMETHODCALLTYPE GetDevice(struct IDirect3DDevice9**  a0) override { d3d9_unhandled("VertexShader9::GetDevice"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetFunction(void* a0, UINT*  a1) override { d3d9_unhandled("VertexShader9::GetFunction"); return D3DERR_INVALIDCALL; }
};
class StubIDirect3DPixelShader9 : public IDirect3DPixelShader9 {
public:
    HRESULT STDMETHODCALLTYPE GetDevice(struct IDirect3DDevice9**  a0) override { d3d9_unhandled("PixelShader9::GetDevice"); return D3DERR_INVALIDCALL; }
    HRESULT STDMETHODCALLTYPE GetFunction(void* a0, UINT*  a1) override { d3d9_unhandled("PixelShader9::GetFunction"); return D3DERR_INVALIDCALL; }
};
