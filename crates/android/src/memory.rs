// ! Rust copies through its own __aeabi_memcpy on this target, several times slower than Android's NEON one.
#[cfg(target_arch = "arm")]
std::arch::global_asm!(
    ".arm",
    ".macro forward name, to",
    ".globl \\name",
    ".hidden \\name",
    ".type \\name, %function",
    "\\name:",
    "b \\to",
    ".endm",
    "forward __aeabi_memcpy, memcpy",
    "forward __aeabi_memcpy4, memcpy",
    "forward __aeabi_memcpy8, memcpy",
    "forward __aeabi_memmove, memmove",
    "forward __aeabi_memmove4, memmove",
    "forward __aeabi_memmove8, memmove",
);
