# binary-firmware

Raw firmware loader (PHASE-02, TASK-02.05.001): analyst-supplied base +
architecture become one `.raw` section; the format **never sniffs** and
never guesses arch/base. Rebasing later rewrites derived VAs only —
stored RVAs survive (App. B.2 rule 3).

**Depends on:** binary-formats, app-domain, shared-types.
Fixture: `fixtures/bin/raw.bin` (patterned bytes).
