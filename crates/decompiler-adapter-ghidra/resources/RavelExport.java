// RAVEL Ghidra headless export contract (TASK-05.02.001).
// Run through Ghidra's supported script mechanism; stdout is one JSON object.
import ghidra.app.decompiler.DecompInterface;
import ghidra.app.decompiler.DecompileResults;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.Function;
import ghidra.util.task.ConsoleTaskMonitor;

public class RavelExport extends ghidra.app.script.GhidraScript {
    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        if (args.length == 0) {
            throw new IllegalArgumentException("RAVEL export requires a function RVA");
        }
        long rva = parseAddress(args[0]);
        Address address = currentProgram.getImageBase().add(rva);
        Function function = currentProgram.getFunctionAt(address);
        if (function == null) {
            throw new IllegalArgumentException("no function at " + args[0]);
        }
        DecompInterface decompiler = new DecompInterface();
        decompiler.openProgram(currentProgram);
        DecompileResults result = decompiler.decompileFunction(
            function, 60, new ConsoleTaskMonitor());
        String text = result.getDecompiledFunction() == null
            ? ""
            : result.getDecompiledFunction().getC();
        printf("{\"function\":\"0x%x\",\"text\":\"%s\",\"source_map\":[{\"line\":1,\"rva\":\"0x%x\"}],\"variables\":[],\"types\":[]}\n",
            rva, jsonEscape(text), rva);
        decompiler.dispose();
    }

    private long parseAddress(String value) {
        String clean = value.startsWith("0x") ? value.substring(2) : value;
        return Long.parseUnsignedLong(clean, 16);
    }

    private String jsonEscape(String value) {
        return value.replace("\\", "\\\\")
            .replace("\"", "\\\"")
            .replace("\r", "\\r")
            .replace("\n", "\\n");
    }
}

// object-fanout-0
