package org.plentysoftware.shell;

/**
 * PlentyOnce (crates/plenty-shell/android/.../PlentyOnce.java, Plenty Core 0.34.7): each reminder delivered once for
 * each time it's due. Run in Check's shell-java job: javac both, then java org.plentysoftware.shell.PlentyOnceTest.
 */
public final class PlentyOnceTest {
    private static int wrong = 0;

    private static void check(boolean ok, String what) {
        if (ok) {
            System.out.println("right: " + what);
        } else {
            System.out.println("WRONG: " + what);
            wrong++;
        }
    }

    public static void main(String[] args) {
        PlentyOnce once = new PlentyOnce(null);
        check(once.first("checkin:p1", 1000L), "a reminder's first delivery goes through");
        check(!once.first("checkin:p1", 1000L), "the same reminder at the same time again (a clock change's alarm) is dropped");
        check(once.delivered("checkin:p1"), "a delivered reminder is known by its id");
        check(!once.delivered("text:9"), "one never delivered isn't");
        check(once.first("checkin:p1", 2000L), "the same reminder at its next time goes through");
        check(!once.first("checkin:p1", 2000L), "and only once");
        check(once.first("text:9", 2000L), "another reminder at the same time goes through");

        PlentyOnce again = new PlentyOnce(once.text());
        check(!again.first("checkin:p1", 2000L), "kept and read back, a repeat is still dropped");
        check(!again.first("text:9", 2000L), "for every reminder kept");
        check(new PlentyOnce("x\ty\n\t\n12\t\nnot a line\n5\tok\n").delivered("ok"), "lines that don't read are left out");

        PlentyOnce many = new PlentyOnce("");
        for (int i = 0; i <= PlentyOnce.KEEP; i++) many.first("r" + i, i);
        check(!many.delivered("r0"), "past " + PlentyOnce.KEEP + " the oldest is forgotten");
        check(many.delivered("r" + PlentyOnce.KEEP), "and the newest kept");

        if (wrong > 0) {
            System.out.println(wrong + " wrong");
            System.exit(1);
        }
        System.out.println("PlentyOnce: right");
    }
}
