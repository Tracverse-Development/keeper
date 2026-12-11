"""How busy this computer is, for the release gate (loop gap G18.2).

On a heavily loaded Mac the live smoke (scripts/bench/smoke.sh) and the release proof (scripts/proof.sh) time out at random steps, and a
timeout then reads like a broken Keeper (2026-12-11: load average 48-68 on 10 cores, three runs
failed at three different steps). So both refuse to start when the 1-minute load average is
over twice the number of cores (KEEPER_ALLOW_LOAD=1 runs it anyway), and every timeout it reports
says how busy the computer was at that moment.

    python3 scripts/bench/load.py          exit 0 when quiet enough, else prints why and exits 1
    from load import note; note()          " (load average now 53.2, 10 cores)"
"""
import os
import sys

#: The smoke refuses above this many runnable processes per core (1-minute load average).
LIMIT_PER_CORE = 2


def judge(load1: float, cores: int, allow: bool) -> tuple:
    """(ok, why): ok when `load1` is at most LIMIT_PER_CORE x `cores`, or `allow` says run anyway."""
    limit = LIMIT_PER_CORE * max(cores, 1)
    if load1 <= limit or allow:
        return True, ''
    return False, (f'This computer is too busy for the live checks: load average {load1:.1f} is over {limit} '
                   f'({LIMIT_PER_CORE} x {cores} cores), so its steps would time out for the computer, not for '
                   'Keeper. Wait until it is quieter, or run anyway with KEEPER_ALLOW_LOAD=1.')


def note(load1: float = None, cores: int = None) -> str:
    """The words added to a timeout: how busy the computer was then."""
    load1 = os.getloadavg()[0] if load1 is None else load1
    cores = (os.cpu_count() or 1) if cores is None else cores
    return f' (load average now {load1:.1f}, {cores} cores)'


if __name__ == '__main__':
    ok, why = judge(os.getloadavg()[0], os.cpu_count() or 1, os.environ.get('KEEPER_ALLOW_LOAD') == '1')
    if not ok:
        print(why)
    sys.exit(0 if ok else 1)
