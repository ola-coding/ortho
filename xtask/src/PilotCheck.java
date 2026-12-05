// What OMG's pilot implementation reports for each model `cargo xtask pilot-check` lists.
// Run by it, with the pilot's jar on the class path:
//
//     java -cp <jar> PilotCheck.java <library folder> <list>
//
// The list holds a line `model <name>` before each model's files, and a line
// `file <path> <shown as> <first line>` for each file, tab-separated. For each issue,
// this prints `issue <model> <severity> <shown as>:<line> <message>`, and then
// `checked <model>` once a model is done.
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import org.eclipse.emf.ecore.resource.Resource;
import org.eclipse.emf.ecore.util.EcoreUtil;
import org.eclipse.xtext.resource.XtextResource;
import org.eclipse.xtext.util.CancelIndicator;
import org.eclipse.xtext.validation.CheckMode;
import org.eclipse.xtext.validation.Issue;
import org.omg.sysml.interactive.SysMLInteractive;
import org.omg.sysml.util.SysMLLibraryUtil;

public class PilotCheck {
    record File(String path, String shownAs, int firstLine) {}

    record Model(String name, List<File> files) {}

    public static void main(String[] args) throws Exception {
        String library = args[0];
        List<Model> models = new ArrayList<>();
        for (String line : Files.readAllLines(Path.of(args[1]))) {
            String[] fields = line.split("\t");
            if (fields[0].equals("model")) {
                models.add(new Model(fields[1], new ArrayList<>()));
            } else if (fields[0].equals("file")) {
                models.getLast().files().add(new File(fields[1], fields[2], Integer.parseInt(fields[3])));
            }
        }
        // A model in one file is processed as the pilot's Jupyter kernel processes a cell,
        // left out of the index, so the next model cannot lean on its names.
        SysMLInteractive shared = session(library);
        for (Model model : models) {
            if (model.files().size() == 1) {
                File file = model.files().getFirst();
                var result = shared.process(Files.readString(Path.of(file.path())), false);
                if (result.getException() != null) {
                    report(model, "ERROR", file, 1, result.getException().toString());
                }
                for (Issue issue : result.getIssues()) {
                    report(model, issue, file);
                }
            } else {
                checkFiles(library, model);
            }
            System.out.println("checked\t" + model.name());
        }
    }

    // A model in several files gets a session of its own: every file is read, and so
    // indexed, before any is validated, so the order they are read in does not matter.
    static void checkFiles(String library, Model model) {
        SysMLInteractive session = session(library);
        List<Resource> resources = new ArrayList<>();
        for (File file : model.files()) {
            resources.add(session.readResource(Path.of(file.path()).toAbsolutePath().toString()));
        }
        for (int i = 0; i < resources.size(); i++) {
            Resource resource = resources.get(i);
            EcoreUtil.resolveAll(resource);
            var validator = ((XtextResource) resource).getResourceServiceProvider().getResourceValidator();
            for (Issue issue : validator.validate(resource, CheckMode.ALL, CancelIndicator.NullImpl)) {
                report(model, issue, model.files().get(i));
            }
        }
    }

    // As SysMLInteractive.loadLibrary, from folders named without spaces, which Windows
    // would otherwise be handed still URL-encoded.
    static SysMLInteractive session(String library) {
        SysMLInteractive session = SysMLInteractive.createInstance();
        session.setVerbose(false);
        String folder = Path.of(library).toAbsolutePath() + "/";
        SysMLLibraryUtil.setModelLibraryDirectory(folder);
        session.readAll(folder + "Kernel_Libraries", false, ".kerml");
        session.readAll(folder + "Systems_Library", false, ".sysml");
        session.readAll(folder + "Domain_Libraries", false, ".sysml");
        return session;
    }

    static void report(Model model, Issue issue, File file) {
        int line = issue.getLineNumber() == null ? 1 : issue.getLineNumber();
        report(model, issue.getSeverity().toString(), file, line, issue.getMessage());
    }

    static void report(Model model, String severity, File file, int line, String message) {
        String at = file.shownAs() + ":" + (file.firstLine() + line - 1);
        System.out.println(String.join("\t", "issue", model.name(), severity, at, message.replace('\n', ' ')));
    }
}
