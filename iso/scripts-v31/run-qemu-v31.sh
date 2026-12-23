#!/bin/bash
# v31 QEMU: live ISO (default) or installed disk (MODE=installed, SECBOOT=1 SMM=1)
HT="$HOME/workspace/tools/host-tools"
export PATH="$HT/usr/bin:$PATH"
export LD_LIBRARY_PATH="$HT/usr/lib/x86_64-linux-gnu:$HT/lib/x86_64-linux-gnu"
export QEMU_MODULE_DIR="$HT/usr/lib/x86_64-linux-gnu/qemu"
OVMF="$HT/usr/share/OVMF"
ISO=$HOME/workspace/chess-os-iso/output/elogos-os-1.0-v31-amd64.iso
DISK=${DISK:-$HOME/workspace/chess-os-iso/qemu-v31-final-disk.qcow2}
[ -f "$DISK" ] || qemu-img create -f qcow2 "$DISK" 20G
VARS=/tmp/v31-vars.fd
[ "${SECBOOT:-0}" = 1 ] && VARS=/tmp/v31-sb-vars.fd
[ "${FRESH_VARS:-0}" = 1 ] && rm -f "$VARS"
[ -f "$VARS" ] || { if [ "${SECBOOT:-0}" = 1 ]; then cp $OVMF/OVMF_VARS_4M.ms.fd "$VARS"; else cp $OVMF/OVMF_VARS_4M.fd "$VARS"; fi; }
CODE=$OVMF/OVMF_CODE_4M.fd
[ "${SECBOOT:-0}" = 1 ] && CODE=$OVMF/OVMF_CODE_4M.secboot.fd
CDROM=(-cdrom "$ISO" -boot order=d)
[ "${MODE:-live}" = installed ] && CDROM=(-boot order=c)
exec qemu-system-x86_64 -L $HT/usr/share/qemu -L $HT/usr/share/seabios -L $HT/usr/lib/ipxe/qemu \
  -machine q35${SMM:+,smm=on} ${SMM:+-global driver=cfi.pflash01,property=secure,value=on} \
  -m ${MEM:-4096} -smp 2 -cpu qemu64 \
  -drive if=pflash,format=raw,readonly=on,file=$CODE \
  -drive if=pflash,format=raw,file="$VARS" \
  "${CDROM[@]}" -drive file="$DISK",format=qcow2,if=virtio \
  -netdev user,id=net0,hostfwd=tcp::2228-:22 -device virtio-net-pci,netdev=net0 -device virtio-vga -device qemu-xhci -device usb-tablet -device usb-kbd \
  -display none -qmp unix:/tmp/chess-v31-qmp.sock,server,nowait \
  -serial file:/tmp/v31-serial.log
