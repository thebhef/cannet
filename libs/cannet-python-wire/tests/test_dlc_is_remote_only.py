"""``Frame.dlc`` carries a Remote frame's requested DLC and nothing else.

python-can's ``Message.dlc`` is set on every frame (a byte count); the
wire's ``dlc`` is ignored for every kind but Remote. These tests lock in
that only a Remote frame's value crosses either boundary.
"""

from __future__ import annotations

import sys
from dataclasses import dataclass
from pathlib import Path


def _ensure_on_path() -> None:
    pkg_root = Path(__file__).resolve().parents[1]
    sys.path.insert(0, str(pkg_root))


_ensure_on_path()


from cannet_python_wire import message_to_frame
from cannet_python_wire._proto import cannet_pb2 as pb
from cannet_python_wire.frame import Frame, FrameKind
from cannet_python_wire.proto import frame_to_proto, proto_to_frame
from cannet_python_wire.python_can import frame_to_message


@dataclass
class _FakeMsg:
    """Just enough of python-can's ``Message`` shape for ``message_to_frame``."""

    data: bytes = b""
    dlc: int = 0
    is_fd: bool = False
    is_remote_frame: bool = False
    timestamp: float = 0.0
    arbitration_id: int = 0x100
    is_extended_id: bool = False
    is_rx: bool = True
    bitrate_switch: bool = False
    error_state_indicator: bool = False
    is_error_frame: bool = False


def _frame(kind: FrameKind, data: bytes = b"", dlc: int = 0) -> Frame:
    return Frame(
        timestamp_ns=1,
        can_id=0x100,
        extended=False,
        is_rx=True,
        data=data,
        kind=kind,
        dlc=dlc,
    )


def test_a_received_message_keeps_its_dlc_only_when_remote() -> None:
    fd = message_to_frame(_FakeMsg(data=bytes(64), dlc=64, is_fd=True))
    classic = message_to_frame(_FakeMsg(data=bytes(8), dlc=8))
    remote = message_to_frame(_FakeMsg(dlc=4, is_remote_frame=True))
    assert (fd.dlc, classic.dlc, remote.dlc) == (0, 0, 4)


def test_only_a_remote_frame_puts_a_dlc_on_the_wire() -> None:
    fd = frame_to_proto(_frame(FrameKind.FD, bytes(64), dlc=64))
    remote = frame_to_proto(_frame(FrameKind.REMOTE, dlc=4))
    assert (fd.dlc, remote.dlc) == (0, 4)


def test_a_wire_dlc_is_read_only_for_a_remote_frame() -> None:
    classic = proto_to_frame(pb.Frame(kind=pb.FRAME_KIND_CLASSIC, data=bytes(3), dlc=8))
    remote = proto_to_frame(pb.Frame(kind=pb.FRAME_KIND_REMOTE, dlc=4))
    assert (classic.dlc, remote.dlc) == (0, 4)


def test_a_transmitted_message_takes_its_dlc_from_the_data_unless_remote() -> None:
    classic = frame_to_message(_frame(FrameKind.CLASSIC, bytes(3), dlc=8))
    remote = frame_to_message(_frame(FrameKind.REMOTE, dlc=4))
    assert (classic.dlc, remote.dlc) == (3, 4)
