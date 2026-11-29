use ube_compiler::{IrBuilder, Lexer, Parser, TextualLlvmEmitter, TypeChecker};

#[test]
fn test_ube_end_to_end_pipeline() {
    let source_code = r#"
        class Status {
            case Pending
            case Approved(long orderId)
            case Rejected(string reason)
        }

        class User(
            long id,
            string name,
            var int age = 0
        ) {
            birthday() {
                this._age = this._age + 1
            }
        }

        class App {
            start() {
                final user = new User(1000, 'Lem', 35)
                user.birthday()

                final obj = { id: 1000, name: 'Lem' }
                Console.printLine('User birthday updated!')
            }
        }
    "#;

    // 1. Lexing & Parsing
    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();
    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    // 2. Type Checking & Semantic Verification
    let mut checker = TypeChecker::new();
    let is_valid = checker.check_program(&program);
    assert!(is_valid, "Type checking failed: {:?}", checker.diagnostics);

    // 3. IR Lowering to SSA CFG
    let mut builder = IrBuilder::new();
    let ir_program = builder.build_program(&program);
    assert_eq!(
        ir_program
            .classes
            .iter()
            .filter(|c| program.items.iter().any(
                |i| matches!(i, ube_compiler::parser::Item::Class(decl) if decl.name == c.name)
            ))
            .count(),
        3
    );

    // 4. LLVM IR Generation
    let mut emitter = TextualLlvmEmitter::new();
    let llvm_ir = emitter.emit_program(&ir_program);

    assert!(llvm_ir.contains("%User = type {"));
    assert!(llvm_ir.contains("define void @User_birthday"));
    assert!(llvm_ir.contains("call void @ube_output_str"));
    assert!(llvm_ir.contains("define i32 @main(i32 %argc, i8** %argv)"));
}

#[test]
fn test_ube_sum_classes_parsing() {
    let source = r#"
        class Direction {
            case North
            case South
            case East
            case West
        }
    "#;

    let lexer = Lexer::new(source);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();
    assert!(
        parser.diagnostics.is_empty(),
        "Parsing sum classes failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    let is_valid = checker.check_program(&program);
    assert!(
        is_valid,
        "Type checking sum classes failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_ube_trait_parsing() {
    let source = r#"
        trait Printable {
            printDetails()
            string getHeader() {
                return '=== PRINTABLE ==='
            }
        }

        class User(long id, string name) {
            printDetails() {
                Console.printLine('User #${this._id}: ${this._name}')
            }
        }
    "#;

    let lexer = Lexer::new(source);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();
    assert!(
        parser.diagnostics.is_empty(),
        "Parsing trait failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    let is_valid = checker.check_program(&program);
    assert!(
        is_valid,
        "Type checking trait failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_person_birthday() {
    let source_code = r#"
        class Person(
            string name,
            var int age
        ) {
            birthday() {
                this._age = this._age + 1
            }
        }

        class App {
            start() {
                final person = new Person('Lem', 35)
                Console.printLine(person.name())
                Console.printLine(person.age())
                person.birthday()
                Console.printLine(person.age())
            }
        }
    "#;

    // 1. Lexing & Parsing
    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();
    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    // 2. Type Checking & Semantic Verification
    let mut checker = TypeChecker::new();
    let is_valid = checker.check_program(&program);
    assert!(is_valid, "Type checking failed: {:?}", checker.diagnostics);

    // 3. IR Lowering to SSA CFG
    let mut builder = IrBuilder::new();
    let ir_program = builder.build_program(&program);
    assert_eq!(
        ir_program
            .classes
            .iter()
            .filter(|c| program.items.iter().any(
                |i| matches!(i, ube_compiler::parser::Item::Class(decl) if decl.name == c.name)
            ))
            .count(),
        2
    );

    // 4. LLVM IR Generation
    let mut emitter = TextualLlvmEmitter::new();
    let llvm_ir = emitter.emit_program(&ir_program);

    assert!(llvm_ir.contains("%Person = type { i8*, i32 }"));
    assert!(llvm_ir.contains("define void @Person_birthday(%Person* %0)"));
    assert!(llvm_ir.contains("call void @ube_output_str"));
    assert!(llvm_ir.contains("call void @ube_output_i64"));
    assert!(llvm_ir.contains("getelementptr inbounds %Person, %Person*"));
    assert!(llvm_ir.contains("store i32 35"));
    assert!(!llvm_ir.contains("void %"));
}

#[test]
fn test_lambda_captures_outer_variables() {
    let source_code = r#"
        class App {
            start() {
                final res = 'Hello from my Ube server!'
                final server = new Server()
                server.get('/', request => Response.ok(res))
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();
    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    let is_valid = checker.check_program(&program);
    assert!(is_valid, "Type checking failed: {:?}", checker.diagnostics);
}

#[test]
fn test_e2e_trait_polymorphism() {
    let source_code = r#"
        trait Printable {
            printDetails()         // Abstract method

            string getHeader() {    // Default implementation
                return '=== PRINTABLE ITEM ==='
            }
        }

        class User(long id, string name) {
            printDetails() { // Concrete implementation
                Console.printLine('User #${this._id}: ${this._name}')
            }
        }

        class Invoice(long id, decimal total) {
            printDetails() { // Concrete implementation
                Console.printLine('Invoice #${this._id}: \$${this._total}')
            }
        }

        class App {
            render(Printable item) { // Accepts any Printable item
                Console.printLine(item.getHeader())
                item.printDetails()
            }

            start() {
                final user = new User(1000L, 'Lem')
                final invoice = new Invoice(5001L, 199.99)

                this.render(user)    // Calls render with a User
                this.render(invoice) // Calls render with an Invoice
            }
        }
    "#;

    // 1. Lexing & Parsing
    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();
    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    // 2. Type Checking & Semantic Verification
    let mut checker = TypeChecker::new();
    let is_valid = checker.check_program(&program);
    assert!(is_valid, "Type checking failed: {:?}", checker.diagnostics);

    // 3. IR Lowering to SSA CFG
    let mut builder = IrBuilder::new();
    let ir_program = builder.build_program(&program);
    assert_eq!(
        ir_program
            .classes
            .iter()
            .filter(|c| program.items.iter().any(
                |i| matches!(i, ube_compiler::parser::Item::Class(decl) if decl.name == c.name)
            ))
            .count(),
        3
    );

    // 4. LLVM IR Generation
    let mut emitter = TextualLlvmEmitter::new();
    let llvm_ir = emitter.emit_program(&ir_program);

    assert!(llvm_ir.contains("%User = type { i64, i8* }"));
    assert!(llvm_ir.contains("%Invoice = type { i64, double }"));
    assert!(llvm_ir.contains("define void @App_render_User(%App*"));
    assert!(llvm_ir.contains("define void @App_render_Invoice(%App*"));
    assert!(llvm_ir.contains("call void @User_printDetails(%User*"));
    assert!(llvm_ir.contains("call void @Invoice_printDetails(%Invoice*"));
    // Indirect calls returning void are legal LLVM, including generated trait
    // dispatch. Verify and execute this program instead of banning that syntax.
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("traits.ll");
    std::fs::write(&source, &llvm_ir).unwrap();
    let runtime = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .join("libube_runtime.a");
    for optimization in ["-O0", "-O2"] {
        let binary = directory.path().join(format!("traits{optimization}"));
        let compiled = std::process::Command::new("clang")
            .args(["-Wno-override-module", optimization])
            .arg(&source)
            .arg(&runtime)
            .args(["-ldl", "-lpthread", "-lm"])
            .arg("-o")
            .arg(&binary)
            .output()
            .unwrap();
        assert!(
            compiled.status.success(),
            "{}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        let output = std::process::Command::new("timeout")
            .arg("15s")
            .arg(&binary)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&output.stdout),
            "=== PRINTABLE ITEM ===\nUser #1000: Lem\n=== PRINTABLE ITEM ===\nInvoice #5001: $199.99\n");
    }
}

#[test]
fn test_e2e_control_flow_and_dynamic_alloc() {
    let source_code = r#"
        class LargeObject(
            long a,
            long b,
            long c,
            long d,
            long e,
            long f,
            long g,
            long h
        )

        class App {
            start() {
                final obj = new LargeObject(1L, 2L, 3L, 4L, 5L, 6L, 7L, 8L)
                final cond = true

                if (cond) {
                    Console.printLine('Condition true')
                } else {
                    Console.printLine('Condition false')
                }

                while {
                    break
                }
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();
    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let ir_program = builder.build_program(&program);

    let mut emitter = TextualLlvmEmitter::new();
    let llvm_ir = emitter.emit_program(&ir_program);

    assert!(llvm_ir.contains("ptrtoint %LargeObject*"));
    assert!(llvm_ir.contains("br i1"));
    assert!(!llvm_ir.contains("call i8* @ube_alloc(i64 32, i64 8)"));
}

#[test]
fn test_e2e_nested_cfg_and_logical_ops() {
    let source_code = r#"
        class App {
            start() {
                final a = true
                final b = false
                final res = not (a and b)
                final comp = 10 > 5

                if (a) {
                    if (b) {
                        Console.printLine('Inner B')
                    }
                    Console.printLine('Outer A')
                }

                while {
                    break
                    Console.printLine('UNREACHABLE DEAD CODE')
                }
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();
    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let ir_program = builder.build_program(&program);

    let mut emitter = TextualLlvmEmitter::new();
    let llvm_ir = emitter.emit_program(&ir_program);

    assert!(llvm_ir.contains("icmp sgt i32 10, 5") || llvm_ir.contains("icmp sgt i64 10, 5"));
    assert!(llvm_ir.contains("and i1"));
    assert!(llvm_ir.contains("icmp eq i1"));
    assert!(!llvm_ir.contains("UNREACHABLE DEAD CODE"));
}

#[test]
fn test_e2e_default_constructor_args() {
    let source_code = r#"
        class User(
            string name,
            var int age = 0
        )

        class App {
            start() {
                final user = new User('Lem')
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();
    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_definitely_returns_if_branches() {
    let source_code = r#"
        class Calculator {
            int compute(bool flag) {
                if (flag) {
                    return 10
                } else {
                    return 20
                }
            }
        }

        class App {
            start() {
                final calc = new Calculator()
                Console.printLine(calc.compute(true))
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();
    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let ir_program = builder.build_program(&program);

    let mut emitter = TextualLlvmEmitter::new();
    let llvm_ir = emitter.emit_program(&ir_program);

    assert!(llvm_ir.contains("define i32 @Calculator_compute"));
    assert!(llvm_ir.contains("ret i64 10") || llvm_ir.contains("ret i32 10"));
    assert!(llvm_ir.contains("ret i64 20") || llvm_ir.contains("ret i32 20"));
}

#[test]
fn test_e2e_go_style_zero_values() {
    let source_code = r#"
        class User(
            long id,
            string name,
            var int age = 18
        )

        class App {
            start() {
                User user
                final u1 = new User()
                final u2 = new User(1000L)
                final u3 = new User(1000L, 'Lem')
                final u4 = new User(1000L, 'Lem', 35)

                Console.printLine(user.id())
                Console.printLine(user.name())
                Console.printLine(u1.age())
                Console.printLine(u2.age())
                Console.printLine(u3.age())
                Console.printLine(u4.age())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();
    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let ir_program = builder.build_program(&program);

    let mut emitter = TextualLlvmEmitter::new();
    let llvm_ir = emitter.emit_program(&ir_program);

    assert!(llvm_ir.contains("call { i8*, i64 } @ube_gc_allocate"));
    assert!(llvm_ir.contains("store i32 18"));
    assert!(llvm_ir.contains("store i32 35"));
}

#[test]
fn test_e2e_go_zero_value_user() {
    let source_code = r#"
        class User(
            long id,
            string name,
            var int age = 18
        )

        class App {
            start() {
                User user

                Console.printLine(user.id())
                Console.printLine(user.name())
                Console.printLine(user.age())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();
    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let ir_program = builder.build_program(&program);

    let mut emitter = TextualLlvmEmitter::new();
    let llvm_ir = emitter.emit_program(&ir_program);

    assert!(llvm_ir.contains("%User = type { i64, i8*, i32 }"));
    assert!(llvm_ir.contains("store i32 0"));
    assert!(!llvm_ir.contains("store i32 18"));
}

#[test]
fn test_e2e_unified_zero_value_instantiation() {
    let source_code = r#"
        class Account(
            long id,
            string holder,
            var int balance = 100
        )

        class App {
            start() {
                Account a1
                final a2 = new Account()
                final a3 = new Account(1000L)
                final a4 = new Account(1000L, 'Lem')
                final a5 = new Account(1000L, 'Lem', 500)

                Console.printLine(a1.balance())
                Console.printLine(a2.balance())
                Console.printLine(a3.balance())
                Console.printLine(a4.balance())
                Console.printLine(a5.balance())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();
    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let ir_program = builder.build_program(&program);

    let mut emitter = TextualLlvmEmitter::new();
    let llvm_ir = emitter.emit_program(&ir_program);

    assert!(llvm_ir.contains("store i32 100"));
    assert!(llvm_ir.contains("store i32 500"));
}

#[test]
fn test_type_checker_constructor_argument_types() {
    let source_code = r#"
        class User(long id, string name)

        class App {
            start() {
                final invalid = new User('Lem', 1000L)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();
    assert!(parser.diagnostics.is_empty());

    let mut checker = TypeChecker::new();
    let is_valid = checker.check_program(&program);
    assert!(
        !is_valid,
        "Type checker should reject mismatched constructor argument types"
    );
    assert!(checker
        .diagnostics
        .iter()
        .any(|d| d.message.contains("Expected") || d.message.contains("argument")));
}

#[test]
fn test_type_checker_variable_decl_type_enforcement() {
    let source_code = r#"
        class App {
            start() {
                int age = 'hello'
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();
    assert!(parser.diagnostics.is_empty());

    let mut checker = TypeChecker::new();
    let is_valid = checker.check_program(&program);
    assert!(
        !is_valid,
        "Type checker should reject mismatched variable initializer type"
    );
}

#[test]
fn test_type_checker_if_condition_bool_enforcement() {
    let source_code = r#"
        class App {
            start() {
                if (123) {
                    Console.printLine('Hello')
                }
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();
    assert!(parser.diagnostics.is_empty());

    let mut checker = TypeChecker::new();
    let is_valid = checker.check_program(&program);
    assert!(
        !is_valid,
        "Type checker should reject non-boolean if condition"
    );
}

#[test]
fn test_e2e_unary_not_lowering() {
    let source_code = r#"
        class App {
            start() {
                final a = false
                final b = not a
                Console.printLine(b)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();
    assert!(parser.diagnostics.is_empty());

    let mut checker = TypeChecker::new();
    assert!(checker.check_program(&program));

    let mut builder = IrBuilder::new();
    let ir_program = builder.build_program(&program);

    let mut emitter = TextualLlvmEmitter::new();
    let llvm_ir = emitter.emit_program(&ir_program);

    assert!(llvm_ir.contains("icmp eq i1"));
}

#[test]
fn test_e2e_trait_return_type_preservation() {
    let source_code = r#"
        trait Item {
            string getTitle()
        }

        class Book(string title) {
            string getTitle() {
                return this._title
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();
    assert!(parser.diagnostics.is_empty());

    let mut checker = TypeChecker::new();
    assert!(checker.check_program(&program));

    let mut builder = IrBuilder::new();
    let ir_program = builder.build_program(&program);

    let mut emitter = TextualLlvmEmitter::new();
    let llvm_ir = emitter.emit_program(&ir_program);

    assert!(llvm_ir.contains("define i8* @Book_getTitle"));
}

#[test]
fn test_e2e_decimal_modulus_lowering() {
    let source_code = r#"
        class App {
            start() {
                final a = 10.5 % 3.2
                Console.printLine(a)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();
    assert!(parser.diagnostics.is_empty());

    let mut checker = TypeChecker::new();
    assert!(checker.check_program(&program));

    let mut builder = IrBuilder::new();
    let ir_program = builder.build_program(&program);

    let mut emitter = TextualLlvmEmitter::new();
    let llvm_ir = emitter.emit_program(&ir_program);

    assert!(llvm_ir.contains("frem double"));
}

#[test]
fn test_e2e_int_and_long_keep_distinct_storage_types() {
    let source_code = r#"
        class App {
            start() {
                int small = 10
                long big = 10L

                Console.printLine(small)
                Console.printLine(big)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let ir_program = builder.build_program(&program);

    assert!(
        builder.diagnostics.is_empty(),
        "IR building failed: {:?}",
        builder.diagnostics
    );

    let mut emitter = TextualLlvmEmitter::new();
    let llvm_ir = emitter.emit_program(&ir_program);

    // int must really be i32.
    assert!(
        llvm_ir.contains("store i32 10"),
        "int literal was not lowered as i32:\n{}",
        llvm_ir
    );

    // long must really be i64.
    assert!(
        llvm_ir.contains("store i64 10"),
        "long literal was not lowered as i64:\n{}",
        llvm_ir
    );
}

#[test]
fn test_e2e_reject_wrong_field_assignment_type() {
    let source_code = r#"
        class User(var int age) {
            corrupt() {
                this._age = 'not an integer'
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    let valid = checker.check_program(&program);

    assert!(!valid, "Ube must reject assigning string to int field");

    assert!(
        !checker.diagnostics.is_empty(),
        "Expected assignment type diagnostic"
    );
}

#[test]
fn test_e2e_reject_wrong_method_argument_type() {
    let source_code = r#"
        class Greeter {
            greet(int times) {
                Console.printLine('Hello')
            }
        }

        class App {
            start() {
                final greeter = new Greeter()

                greeter.greet('wrong')
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    let valid = checker.check_program(&program);

    assert!(
        !valid,
        "Method expects int but string argument was accepted"
    );

    assert!(
        !checker.diagnostics.is_empty(),
        "Expected method argument type diagnostic"
    );
}

#[test]
fn test_e2e_application_startup_uses_zero_initialization() {
    let source_code = r#"
        class App(
            var int port = 8080
        ) {
            start() {
                Console.printLine(this.port())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let ir_program = builder.build_program(&program);

    assert!(
        builder.diagnostics.is_empty(),
        "IR building failed: {:?}",
        builder.diagnostics
    );

    let mut emitter = TextualLlvmEmitter::new();
    let llvm_ir = emitter.emit_program(&ir_program);

    // Startup ignores constructor defaults and uses the shared zero initializer.
    assert!(
        llvm_ir.contains("store i32 0")
            && !llvm_ir.contains("store i32 8080")
            && llvm_ir.contains("@__ube.internal_zero(i8* null)"),
        "App startup did not use zero initialization:\n{}",
        llvm_ir
    );
}

#[test]
fn test_e2e_abstract_trait_nonvoid_method_never_returns_void() {
    let source_code = r#"
        trait Item {
            string title()
        }

        class App {
            start() {}
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let ir_program = builder.build_program(&program);

    let mut emitter = TextualLlvmEmitter::new();
    let llvm_ir = emitter.emit_program(&ir_program);

    if let Some(start) = llvm_ir.find("define i8* @Item_title") {
        let remaining = &llvm_ir[start..];
        let end = remaining.find("\n}").unwrap_or(remaining.len());
        let trait_function = &remaining[..end];

        assert!(
            !trait_function.contains("ret void"),
            "Non-void trait method generated ret void:\n{}",
            trait_function
        );
    } else {
        assert!(
            llvm_ir.contains("declare i8* @Item_title"),
            "Expected a valid abstract trait declaration:\n{}",
            llvm_ir
        );
    }
}

#[test]
fn test_e2e_reject_invalid_binary_operand_types() {
    let source_code = r#"
        class App {
            start() {
                final bad = 10 and 20
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    let valid = checker.check_program(&program);

    assert!(!valid, "'and' must require bool operands");

    assert!(
        !checker.diagnostics.is_empty(),
        "Expected invalid binary operand diagnostic"
    );
}

#[test]
fn test_e2e_string_interpolation_is_not_literal_text() {
    let source_code = r#"
        class App {
            start() {
                final name = 'Lem'

                Console.printLine('Hello ${name}')
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let ir_program = builder.build_program(&program);

    let mut emitter = TextualLlvmEmitter::new();
    let llvm_ir = emitter.emit_program(&ir_program);

    // "${name}" must have been parsed/evaluated,
    // not embedded in the final constant.
    assert!(
        !llvm_ir.contains("${name}"),
        "Interpolation was emitted as literal text:\n{}",
        llvm_ir
    );
}

#[test]
fn test_e2e_unsupported_binary_never_panics_backend() {
    let source_code = r#"
        class App {
            start() {
                final range = 1 .. 10
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Unexpected semantic failure: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let ir_program = builder.build_program(&program);

    // If Range is not implemented yet, a builder diagnostic is valid.
    if !builder.diagnostics.is_empty() {
        return;
    }

    // If the builder accepts it, the LLVM backend must not panic.
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut emitter = TextualLlvmEmitter::new();
        emitter.emit_program(&ir_program)
    }));

    assert!(
        result.is_ok(),
        "LLVM emitter panicked on a parser-supported binary operator"
    );
}

#[test]
fn test_e2e_trait_declared_return_types_preserved_across_all_types() {
    let source_code = r#"
        trait DataSupplier {
            int count()
            long timestamp()
            decimal ratio()
            bool isValid()
            string code()
        }

        class Service(
            int _count,
            long _timestamp,
            decimal _ratio,
            bool _isValid,
            string _code
        ) {
            int count() {
                return this._count
            }
            long timestamp() {
                return this._timestamp
            }
            decimal ratio() {
                return this._ratio
            }
            bool isValid() {
                return this._isValid
            }
            string code() {
                return this._code
            }
        }

        class App {
            start() {
                final s = new Service(42, 1000L, 3.14, true, 'OK')
                Console.printLine(s.count())
                Console.printLine(s.timestamp())
                Console.printLine(s.ratio())
                Console.printLine(s.isValid())
                Console.printLine(s.code())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let ir_program = builder.build_program(&program);

    assert!(
        builder.diagnostics.is_empty(),
        "IR building failed: {:?}",
        builder.diagnostics
    );

    let mut emitter = TextualLlvmEmitter::new();
    let llvm_ir = emitter.emit_program(&ir_program);

    // Verify declared return types on functions
    assert!(
        llvm_ir.contains("define i32 @Service_count"),
        "int return type missing:\n{}",
        llvm_ir
    );
    assert!(
        llvm_ir.contains("define i64 @Service_timestamp"),
        "long return type missing:\n{}",
        llvm_ir
    );
    assert!(
        llvm_ir.contains("define double @Service_ratio"),
        "decimal return type missing:\n{}",
        llvm_ir
    );
    assert!(
        llvm_ir.contains("define i1 @Service_isValid"),
        "bool return type missing:\n{}",
        llvm_ir
    );
    assert!(
        llvm_ir.contains("define i8* @Service_code"),
        "string return type missing:\n{}",
        llvm_ir
    );
}

#[test]
fn test_e2e_range_expression_emits_graceful_diagnostic() {
    let source_code = r#"
        class App {
            start() {
                final numbers = 1 .. 10
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    let mut checker = TypeChecker::new();
    let _checked = checker.check_program(&program);

    let mut builder = IrBuilder::new();
    let _ir_program = builder.build_program(&program);

    assert!(
        !parser.diagnostics.is_empty()
            || !checker.diagnostics.is_empty()
            || !builder.diagnostics.is_empty(),
        "Expected range expression '..' to produce diagnostic error"
    );
}

#[test]
fn test_e2e_bare_unsupported_function_call_emits_diagnostic() {
    let source_code = r#"
        class App {
            start() {
                doSomething()
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    let mut checker = TypeChecker::new();
    let _checked = checker.check_program(&program);

    let mut builder = IrBuilder::new();
    let _ir_program = builder.build_program(&program);

    assert!(
        !parser.diagnostics.is_empty()
            || !checker.diagnostics.is_empty()
            || !builder.diagnostics.is_empty(),
        "Expected bare unsupported call 'doSomething()' to produce diagnostic error"
    );
}

#[test]
fn test_e2e_unsupported_member_access_emits_diagnostic() {
    let source_code = r#"
        class App {
            start() {
                final x = 42
                Console.printLine(x.invalid_member)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    let mut checker = TypeChecker::new();
    let _checked = checker.check_program(&program);

    let mut builder = IrBuilder::new();
    let _ir_program = builder.build_program(&program);

    assert!(
        !parser.diagnostics.is_empty()
            || !checker.diagnostics.is_empty()
            || !builder.diagnostics.is_empty(),
        "Expected unresolvable member access to produce diagnostic error"
    );
}

#[test]
fn test_e2e_invalid_assignment_target_emits_diagnostic() {
    let source_code = r#"
        class App {
            start() {
                (10 + 20) = 100
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    let mut checker = TypeChecker::new();
    let _checked = checker.check_program(&program);

    let mut builder = IrBuilder::new();
    let _ir_program = builder.build_program(&program);

    assert!(
        !parser.diagnostics.is_empty()
            || !checker.diagnostics.is_empty()
            || !builder.diagnostics.is_empty(),
        "Expected invalid assignment target '(10 + 20) = 100' to produce diagnostic error"
    );
}

#[test]
fn test_e2e_optional_chaining_emits_diagnostic_until_supported() {
    let source_code = r#"
        class User(var string name)

        class App {
            start() {
                final u = new User('Alice')
                Console.printLine(u?.name)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    let mut checker = TypeChecker::new();
    let _checked = checker.check_program(&program);

    let mut builder = IrBuilder::new();
    let _ir_program = builder.build_program(&program);

    assert!(
        !parser.diagnostics.is_empty()
            || !checker.diagnostics.is_empty()
            || !builder.diagnostics.is_empty(),
        "Expected optional member access '?.' to produce diagnostic error until supported"
    );
}

#[test]
fn test_e2e_break_and_continue_outside_loop_emits_diagnostic() {
    let break_source = r#"
        class App {
            start() {
                break
            }
        }
    "#;

    let lexer1 = Lexer::new(break_source);
    let mut parser1 = Parser::new(lexer1);
    let program1 = parser1.parse_program();
    let mut checker1 = TypeChecker::new();
    checker1.check_program(&program1);

    assert!(
        !checker1.diagnostics.is_empty(),
        "Expected 'break' outside loop to produce diagnostic error"
    );

    let continue_source = r#"
        class App {
            start() {
                continue
            }
        }
    "#;

    let lexer2 = Lexer::new(continue_source);
    let mut parser2 = Parser::new(lexer2);
    let program2 = parser2.parse_program();
    let mut checker2 = TypeChecker::new();
    checker2.check_program(&program2);

    assert!(
        !checker2.diagnostics.is_empty(),
        "Expected 'continue' outside loop to produce diagnostic error"
    );
}

#[test]
fn test_e2e_invalid_unary_operands_emit_diagnostic() {
    let not_int_source = r#"
        class App {
            start() {
                final x = not 123
            }
        }
    "#;

    let lexer1 = Lexer::new(not_int_source);
    let mut parser1 = Parser::new(lexer1);
    let program1 = parser1.parse_program();
    let mut checker1 = TypeChecker::new();
    checker1.check_program(&program1);

    assert!(
        !checker1.diagnostics.is_empty(),
        "Expected 'not 123' to produce diagnostic error"
    );

    let neg_bool_source = r#"
        class App {
            start() {
                final y = -true
            }
        }
    "#;

    let lexer2 = Lexer::new(neg_bool_source);
    let mut parser2 = Parser::new(lexer2);
    let program2 = parser2.parse_program();
    let mut checker2 = TypeChecker::new();
    checker2.check_program(&program2);

    assert!(
        !checker2.diagnostics.is_empty(),
        "Expected '-true' to produce diagnostic error"
    );
}

#[test]
fn test_e2e_try_check_no_error_flow() {
    let source_code = r#"
        
        class App {
            start() {
                try {
                    Console.printLine('Step 1')
        
                }
                catch (Error err) {
                    Console.printLine('Error occurred')
                }
        
                finally {
                    Console.printLine('Cleanup')
                }
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let ir_program = builder.build_program(&program);

    assert!(
        builder.diagnostics.is_empty(),
        "IR building failed: {:?}",
        builder.diagnostics
    );

    let mut emitter = TextualLlvmEmitter::new();
    let llvm_ir = emitter.emit_program(&ir_program);

    assert!(
        llvm_ir.contains("define i32 @main"),
        "LLVM emission failed for try/catch no-error flow"
    );
}

#[test]
fn test_e2e_try_raise_check_error_flow() {
    let source_code = r#"
        
        class CustomError(string _message) {
            string message() {
                return this._message
            }
        }
        
        class App {
            start() {
                try {
                    Console.printLine('Before throw')
                    throw(new CustomError('Something went wrong'))
        
                }
                catch (Error err) {
                    Console.printLine('Handled error')
                }
        
                finally {
                    Console.printLine('Cleanup always runs')
                }
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let ir_program = builder.build_program(&program);

    assert!(
        builder.diagnostics.is_empty(),
        "IR building failed: {:?}",
        builder.diagnostics
    );

    let mut emitter = TextualLlvmEmitter::new();
    let llvm_ir = emitter.emit_program(&ir_program);

    assert!(
        llvm_ir.contains("define i32 @main"),
        "LLVM emission failed for try/throw/catch error flow"
    );
}

#[test]
fn test_e2e_throw_outside_try_is_valid() {
    let source_code = r#"
        class App {
            start() {
                throw('Error outside try')
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    let mut checker = TypeChecker::new();
    checker.check_program(&program);

    assert!(
        checker.diagnostics.is_empty(),
        "Throw outside try must propagate: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_try_raise_string_interpolation_flow() {
    let source_code = r#"
        
        class App {
            start() {
                try {
                    throw('an error occurred')
        
                }
                catch (Error error) {
                    Console.printLine('${error}')
                }
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let ir_program = builder.build_program(&program);

    assert!(
        builder.diagnostics.is_empty(),
        "IR building failed: {:?}",
        builder.diagnostics
    );

    let mut emitter = TextualLlvmEmitter::new();
    let llvm_ir = emitter.emit_program(&ir_program);

    assert!(
        llvm_ir.contains("define i32 @main"),
        "LLVM emission failed for try/throw string interpolation flow"
    );
}

#[test]
fn test_e2e_raise_primitive_emits_diagnostic() {
    let source_code = r#"
        
        class App {
            start() {
                try {
                    throw(123)
        
                }
                finally {
                    Console.printLine('Cleanup')
                }
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    let mut checker = TypeChecker::new();
    let is_valid = checker.check_program(&program);

    assert!(
        !is_valid,
        "Type checker must reject throwing primitive numbers"
    );

    assert!(
        checker.diagnostics.iter().any(|d| d
            .message
            .contains("throw target must be a string or satisfy 'Error'")),
        "Expected primitive throw diagnostic, got: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_raise_custom_class_error_trait() {
    let source_code = r#"
        
        class CustomError(
          int code,
          string rawMsg
        ) {
            string message() {
                return 'Error ${this._code}: ${this._rawMsg}'
            }
        }
        
        class App {
            start() {
                try {
                    throw(
                      new CustomError(
                        404,
                        'Not Found'
                      )
                    )
        
                }
                catch (Error err) {
                    Console.printLine(err.message())
                }
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking custom error class failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let _ir_program = builder.build_program(&program);

    assert!(
        builder.diagnostics.is_empty(),
        "IR building custom error class failed: {:?}",
        builder.diagnostics
    );
}

#[test]
fn test_e2e_list_literal_indexing_and_methods() {
    let source_code = r#"
        class App {
            start() {
                final numbers = [10, 20, 30]
                numbers.add(40)
                Console.printLine(numbers[0])
                Console.printLine(numbers.length())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing list literal failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking list literal failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_map_literal_indexing_and_length() {
    let source_code = r#"
        class App {
            start() {
                final scores = [1000L: 95, 1001L: 88]
                Console.printLine(scores[1000L])
                Console.printLine(scores.length())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing map literal failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking map literal failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_list_index_out_of_bounds_raises_error() {
    let source_code = r#"
        
        class App {
            start() {
                try {
                    final list = [1, 2]
                    Console.printLine(list[10])
        
                }
                catch (Error err) {
                    Console.printLine(err.message())
                }
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing list out of bounds failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking list out of bounds failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_async_spawn_and_await() {
    let source_code = r#"
        class App {
            int fetchScore(int id) {
                return 95
            }

            start() {
                final task = Async.start(() => this.fetchScore(1000))
                final score = task.await()
                Console.printLine(score)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing async fetchScore failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking async fetchScore failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_async_task_raise_rethrown_on_await() {
    let source_code = r#"
        
        class App {
            riskyTask() {
                throw('async task error')
            }
        
            start() {
                try {
                    final task = Async.start(() => this.riskyTask())
                    task.await()
        
                }
                catch (Error err) {
                    Console.printLine(err.message())
                }
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing async riskyTask failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking async riskyTask failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_channel_send_and_receive() {
    let source_code = r#"
        class App {
            start() {
                final ch = new Channel()
                ch.send(100).await()
                final val = ch.receive().await()
                Console.printLine(val)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing channel send and receive failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking channel send and receive failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_async_expression_spawn() {
    let source_code = r#"
        class App {
            start() {
                final task = Async.start(() => (10 + 20))
                final val = task.await()
                Console.printLine(val)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing inline async expression failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking inline async expression failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let ir = builder.build_program(&program);
    assert!(
        builder.diagnostics.is_empty(),
        "IR lowering failed: {:?}",
        builder.diagnostics
    );
    assert!(ir
        .functions
        .iter()
        .any(|function| function.class_name.starts_with("UbeAsyncExpr")));
    let mut emitter = TextualLlvmEmitter::new();
    let llvm = emitter.emit_program(&ir);
    assert!(llvm.contains("@ube_async_expr_thunk_0"));
    assert!(llvm.contains("@UbeAsyncExpr0_run"));
}

#[test]
fn test_e2e_typed_closable_channel() {
    let source = r#"
        class App {
            start() {
                (Channel of string) messages = new (Channel of string)(2)
                final receivedTask = messages.receive()
                final sentTask = messages.send('hello')
                final sent = sentTask.await()
                final received = receivedTask.await()
                messages.close()
                Console.printLine(received)
            }
        }
    "#;
    let mut parser = Parser::new(Lexer::new(source));
    let program = parser.parse_program();
    assert!(
        parser.diagnostics.is_empty(),
        "Parsing typed channel failed: {:?}",
        parser.diagnostics
    );
    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking typed channel failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let ir = builder.build_program(&program);
    assert!(
        builder.diagnostics.is_empty(),
        "IR lowering failed: {:?}",
        builder.diagnostics
    );
    let mut emitter = TextualLlvmEmitter::new();
    let llvm = emitter.emit_program(&ir);
    assert!(llvm.contains("@ube_channel_create_capacity"));
    assert!(llvm.contains("call i8* @ube_channel_send_value_async("));
    assert!(llvm.contains("call i8* @ube_channel_recv_async("));
    assert!(llvm.contains("@ube_channel_close"));
    assert!(
        !llvm.contains("call i1 @ube_channel_send("),
        "send must not block"
    );
    assert!(
        !llvm.contains("call i64 @ube_channel_recv("),
        "receive must not block"
    );
}

#[test]
fn test_async_task_errors_route_to_try_catch() {
    let source = r#"
        
        class App {
            int fail() {
                throw('task failed')
            }
        
            start() {
                try {
                    final result = Async.start(() => this.fail()).await()
                    Console.printLine(result)
        
                }
                catch (Error err) {
                    Console.printLine(err.message())
                }
            }
        }
    "#;
    let mut parser = Parser::new(Lexer::new(source));
    let program = parser.parse_program();
    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let ir = builder.build_program(&program);
    assert!(
        builder.diagnostics.is_empty(),
        "IR lowering failed: {:?}",
        builder.diagnostics
    );

    let mut emitter = TextualLlvmEmitter::new();
    let llvm = emitter.emit_program(&ir);
    assert!(llvm.contains("call void @ube_exception_set"));
    assert!(llvm.contains("call i8* @ube_exception_take"));
    assert!(llvm.contains("call i8* @ube_exception_poll_cancel"));
    assert!(llvm.contains("call i8* @ube_object_method"));
}

#[test]
fn test_e2e_multiple_async_tasks_concurrent_await() {
    let source_code = r#"
        class App {
            int compute(int val) {
                return val * 2
            }

            start() {
                final t1 = Async.start(() => this.compute(10))
                final t2 = Async.start(() => this.compute(20))
                final r1 = t1.await()
                final r2 = t2.await()
                Console.printLine(r1 + r2)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing multiple concurrent async tasks failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking multiple concurrent async tasks failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_try_check_inside_async_method_body() {
    let source_code = r#"
        
        class App {
            int safeTask() {
                var res = 0
                try {
                    throw('inner async error')
        
                }
                catch (Error err) {
                    res = 42
                }
                return res
            }
        
            start() {
                final task = Async.start(() => this.safeTask())
                final res = task.await()
                Console.printLine(res)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing try/catch inside async method failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking try/catch inside async method failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_task_all_combinator_success() {
    let source_code = r#"
        class App {
            start() {
                final tasks = [Async.start(() => 10), Async.start(() => 20)]
                final results = Async.all(tasks).await()
                Console.printLine(results.length())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Async.all failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Async.all failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_task_all_combinator_fail_fast() {
    let source_code = r#"
        
        class App {
            failingTask() {
                throw('task 2 failed')
            }
        
            start() {
                try {
                    final tasks = [Async.start(() => 10), Async.start(() => this.failingTask())]
                    Async.all(tasks).await()
        
                }
                catch (Error err) {
                    Console.printLine(err.message())
                }
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Async.all fail-fast failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Async.all fail-fast failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_task_any_and_race_combinators() {
    let source_code = r#"
        class App {
            start() {
                final t1 = Async.start(() => 100)
                final t2 = Async.start(() => 200)
                final winner = Async.race([t1, t2]).await()
                Console.printLine(winner)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Async.race failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Async.race failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_task_all_settled_combinator() {
    let source_code = r#"
        class App {
            start() {
                final tasks = [Async.start(() => 10), Async.start(() => 20)]
                final settled = Async.allSettled(tasks).await()
                Console.printLine(settled.length())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Async.allSettled failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Async.allSettled failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_task_timeout_wraps_any_task() {
    let source_code = r#"
        
        class App {
            start() {
                (Channel of int) inbox = new (Channel of int)(1)
                try {
                    final quick = (Async.start(() => 500)).timeout(2000).await()
                    Console.printLine(quick)
                    final message = inbox.receive().timeout(50).await()
                    Console.printLine(message)
        
                }
                catch (Error err) {
                    Console.printLine(err.message())
                }
            }
        }
    "#;

    let mut parser = Parser::new(Lexer::new(source_code));
    let program = parser.parse_program();
    assert!(
        parser.diagnostics.is_empty(),
        "Parsing timeout failed: {:?}",
        parser.diagnostics
    );
    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking timeout failed: {:?}",
        checker.diagnostics
    );
    let mut builder = IrBuilder::new();
    let ir = builder.build_program(&program);
    assert!(
        builder.diagnostics.is_empty(),
        "IR lowering failed: {:?}",
        builder.diagnostics
    );
    let llvm = TextualLlvmEmitter::new().emit_program(&ir);
    assert!(llvm.contains("call i8* @ube_task_timeout("));
}

#[test]
fn test_removed_concurrency_forms_are_rejected() {
    let removed_task_async = r#"
        class App {
            start() {
                final task = Async.async(10 + 20)
                Console.printLine(await task)
            }
        }
    "#;
    let mut parser = Parser::new(Lexer::new(removed_task_async));
    let program = parser.parse_program();
    let mut checker = TypeChecker::new();
    assert!(!checker.check_program(&program));
    assert!(
        checker
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("Async.async(...) was removed")),
        "{:?}",
        checker.diagnostics
    );

    let task_arithmetic = r#"
        class App {
            start() {
                final task = async 40 + 2
            }
        }
    "#;
    let mut parser = Parser::new(Lexer::new(task_arithmetic));
    let program = parser.parse_program();
    let mut checker = TypeChecker::new();
    assert!(!checker.check_program(&program));
    assert!(checker
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.message.contains("`async (a + b)`")));

    let removed_await_and_cancel = r#"
        class App {
            start() {
                final value = awaitAndCancel(async 1, 100)
            }
        }
    "#;
    let mut parser = Parser::new(Lexer::new(removed_await_and_cancel));
    let program = parser.parse_program();
    let mut checker = TypeChecker::new();
    assert!(!parser.diagnostics.is_empty() || !checker.check_program(&program));
}

#[test]
fn test_unguarded_await_failure_stops_or_propagates() {
    let source = r#"
        class App {
            int fail() {
                throw('boom')
            }

            int relay() {
                final value = Async.start(() => this.fail()).await()
                return value
            }

            start() {
                final value = Async.start(() => this.relay()).await()
                Console.printLine(value)
            }
        }
    "#;
    let mut parser = Parser::new(Lexer::new(source));
    let program = parser.parse_program();
    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );
    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking failed: {:?}",
        checker.diagnostics
    );
    let mut builder = IrBuilder::new();
    let ir = builder.build_program(&program);
    assert!(
        builder.diagnostics.is_empty(),
        "IR lowering failed: {:?}",
        builder.diagnostics
    );
    let llvm = TextualLlvmEmitter::new().emit_program(&ir);
    assert!(llvm.contains("call void @ube_exception_set("));
    assert!(llvm.contains("call void @ube_exception_fail_unhandled()"));
}

#[test]
fn test_e2e_datetime_factories_and_getters() {
    let source_code = r#"
        class App {
            start() {
                final dt = DateTime.of(2026, 8, 31, 14, 30)
                Console.printLine(dt.year())
                Console.printLine(dt.month())
                Console.printLine(dt.day())
                Console.printLine(dt.hour())
                Console.printLine(dt.minute())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing DateTime factories failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking DateTime factories failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_datetime_arithmetic_and_diff() {
    let source_code = r#"
        class App {
            start() {
                final start = DateTime.of(2026, 8, 31, 12, 0)
                final later = start.addHours(2)
                Console.printLine(later.hour())
                final diffSec = later.differenceInSeconds(start)
                Console.printLine(diffSec)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing DateTime arithmetic failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking DateTime arithmetic failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_datetime_formatting_and_parsing() {
    let source_code = r#"
        class App {
            start() {
                final dt = DateTime.parse('2026-08-31T14:30:00+08:00')
                final formatted = dt.format('yyyy-MM-dd HH:mm:ss')
                Console.printLine(formatted)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing DateTime formatting and parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking DateTime formatting and parsing failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_duration_and_addition() {
    let source_code = r#"
        class App {
            start() {
                final start = DateTime.of(2026, 8, 31, 10, 0)
                final dur = Duration.hours(3)
                final end = start.addDuration(dur)
                Console.printLine(end.hour())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Duration addition failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Duration addition failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_datetime_instant_timezone_invariance() {
    let source_code = r#"
        class App {
            start() {
                final manila = DateTime.of(2026, 8, 31, 17, 0, 'Asia/Manila')
                final tokyo = manila.in('Asia/Tokyo')
                Console.printLine(manila.timestamp() == tokyo.timestamp())
                Console.printLine(manila.hour())
                Console.printLine(tokyo.hour())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing timezone invariance failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking timezone invariance failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_datetime_unix_timestamp_factories() {
    let source_code = r#"
        class App {
            start() {
                final dt = DateTime.fromUnix(1788159600)
                final sec = dt.unix()
                final ms = dt.unixMilliseconds()
                Console.printLine(sec)
                Console.printLine(ms)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Unix timestamp factories failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Unix timestamp factories failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_financial_money_factories_and_getters() {
    let source_code = r#"
        class App {
            start() {
                final balance = Money.php(1250.75)
                Console.printLine(balance.amount())
                final curr = balance.currency()
                Console.printLine(curr.code())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Money factories failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Money factories failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_financial_money_addition() {
    let source_code = r#"
        class App {
            start() {
                final subtotal = Money.php(1000)
                final shipping = Money.php(100)
                final total = subtotal.add(shipping)
                Console.printLine(total.amount())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Money addition failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Money addition failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_financial_exchange_conversion() {
    let source_code = r#"
        class App {
            start() {
                final dollar = Money.usd(100)
                final rate = 58.50
                final converted = Exchange.convert(dollar, Currency.PHP, rate)
                Console.printLine(converted.amount())
                final curr = converted.currency()
                Console.printLine(curr.code())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Exchange conversion failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Exchange conversion failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_financial_percent_and_rate_multiplication() {
    let source_code = r#"
        class App {
            start() {
                final price = Money.php(1000)
                final vat = new Percent(12)
                final tax = price.multiply(vat)
                Console.printLine(tax.amount())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Percent multiplication failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Percent multiplication failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_geo_point_and_distance_getters() {
    let source_code = r#"
        class App {
            start() {
                final p = new GeoPoint(14.5995, 120.9842)
                Console.printLine(p.latitude())
                Console.printLine(p.longitude())
                final d = Distance.kilometers(5.5)
                Console.printLine(d.kilometers())
                Console.printLine(d.meters())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing GeoPoint and Distance getters failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking GeoPoint and Distance getters failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_geo_distance_and_bearing() {
    let source_code = r#"
        class App {
            start() {
                final home = new GeoPoint(14.58, 121.12)
                final provider = new GeoPoint(14.60, 121.10)
                final dist = home.distanceTo(provider)
                Console.printLine(dist.kilometers())
                final bearing = home.bearingTo(provider)
                Console.printLine(bearing)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing distanceTo and bearingTo failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking distanceTo and bearingTo failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_geo_bounds_contains() {
    let source_code = r#"
        class App {
            start() {
                final sw = new GeoPoint(14.0, 120.0)
                final ne = new GeoPoint(15.0, 121.0)
                final bounds = new GeoBounds(sw, ne)
                final target = new GeoPoint(14.5, 120.5)
                Console.printLine(bounds.contains(target))
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing GeoBounds contains failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking GeoBounds contains failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_geolocation_current_and_error() {
    let source_code = r#"
        
        class App {
            start() {
                try {
                    final pos = Geolocation.current()
                    Console.printLine(pos.latitude())
        
                }
                catch (Error err) {
                    Console.printLine(err.message())
                }
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Geolocation current failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Geolocation current failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_math_constants_roots_powers() {
    let source_code = r#"
        class App {
            start() {
                final pi = Math.PI
                Console.printLine(pi)
                final sq = Math.squareRoot(144)
                Console.printLine(sq)
                final pow = Math.power(2, 8)
                Console.printLine(pow)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Math roots and powers failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Math roots and powers failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_math_rounding_clamp_sign() {
    let source_code = r#"
        class App {
            start() {
                Console.printLine(Math.round(12.56))
                Console.printLine(Math.clamp(150, 0, 100))
                Console.printLine(Math.sign(-42))
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Math rounding and clamp failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Math rounding and clamp failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_math_integer_gcd_lcm_even_odd() {
    let source_code = r#"
        class App {
            start() {
                Console.printLine(Math.greatestCommonDivisor(48, 18))
                Console.printLine(Math.leastCommonMultiple(12, 18))
                Console.printLine(Math.isEven(10))
                Console.printLine(Math.isOdd(7))
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Math gcd and lcm failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Math gcd and lcm failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_random_securerandom_statistics() {
    let source_code = r#"
        class App {
            start() {
                final rInt = Random.int(1, 100)
                Console.printLine(rInt > 0)
                final secBytes = SecureRandom.bytes(16)
                Console.printLine(secBytes.length())
                final stats = [10.0, 20.0, 30.0]
                Console.printLine(Statistics.mean(stats))
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Random and Statistics failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Random and Statistics failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_probability_combinatorics() {
    let source_code = r#"
        class App {
            start() {
                final nCr = Probability.combinations(5, 2)
                final nPr = Probability.permutations(5, 2)
                final fact = Probability.factorial(5)
                Console.printLine(nCr)
                Console.printLine(nPr)
                Console.printLine(fact)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Probability combinatorics failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Probability combinatorics failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_probability_distributions() {
    let source_code = r#"
        class App {
            start() {
                final pdf = Probability.normal(0, 0, 1)
                Console.printLine(pdf)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Probability distributions failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Probability distributions failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_statistics_descriptive_and_correlation() {
    let source_code = r#"
        class App {
            start() {
                final data = [10.0, 20.0, 30.0, 40.0, 50.0]
                Console.printLine(Statistics.mean(data))
                Console.printLine(Statistics.median(data))
                Console.printLine(Statistics.percentile(data, 50))
                final x = [1.0, 2.0, 3.0]
                final y = [2.0, 4.0, 6.0]
                Console.printLine(Statistics.correlation(x, y))
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Statistics correlation failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Statistics correlation failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_file_write_read_exists_delete() {
    let source_code = r#"
        class App {
            start() {
                final path = 'test_file_rw.txt'
                File.write(path, 'Hello Ube File API')
                Console.printLine(File.exists(path))
                final content = File.read(path)
                Console.printLine(content)
                File.delete(path)
                Console.printLine(File.exists(path))
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing File write read failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking File write read failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_file_open_object_read_after_close() {
    let source_code = r#"
        
        class App {
            start() {
                final path = 'test_obj_file.txt'
                File.write(
                  path,
                  'File Object Line'
                )
                final file = File.open(path)
                try {
                    final text = file.read()
                    Console.printLine(text)
        
                }
                catch (Error err) {
                    Console.printLine(err.message())
                }
                finally { file.close() }
                File.delete(path)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing File open object failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking File open object failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_file_info_metadata() {
    let source_code = r#"
        class App {
            start() {
                final path = 'test_info.txt'
                File.write(path, 'Metadata test')
                final info = File.info(path)
                Console.printLine(info.size() > 0)
                Console.printLine(info.isDirectory())
                File.delete(path)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing File info metadata failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking File info metadata failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_directory_and_path_operations() {
    let source_code = r#"
        class App {
            start() {
                final p = Path.join('/home/user', 'config.json')
                Console.printLine(Path.filename(p))
                Console.printLine(Path.extension(p))
                final dir = 'test_dir_logs'
                Directory.create(dir)
                final files = Directory.list('.')
                Console.printLine(files.length() >= 0)
                Directory.delete(dir)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Directory and Path failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Directory and Path failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_file_error_handling_try_check() {
    let source_code = r#"
        
        class App {
            start() {
                try {
                    final content = File.read('non_existent_file_999.txt')
                    Console.printLine(content)
        
                }
                catch (Error err) {
                    if (err is FileNotFoundError) {
                        Console.printLine('File does not exist')
                    }
                }
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing File error handling failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking File error handling failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_server_route_registration_and_response_factories_typecheck() {
    let source_code = r#"
        class App {
            start() {
                final server = new Server()
                server.get('/users', (Request request) => {
                    return Response.ok('User list')
                })
                server.post('/users', (Request request) => {
                    return Response.created('User created')
                })
                Console.printLine(server.port())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Server routes failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Server routes failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_server_request_path_query_headers_typecheck() {
    let source_code = r#"
        class App {
            start() {
                final server = new Server()
                server.get('/users/{id}', (Request request) => {
                    final id = request.pathLong('id')
                    final auth = request.header('Authorization')
                    if (id == 0) {
                        return Response.notFound('User not found')
                    }
                    return Response.json('{"id": 1, "name": "Alice"}')
                })
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Server Request path and headers failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Server Request path and headers failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_server_java_handler_and_try_syntax_typecheck() {
    let source_code = r#"
        
        class App {
            start() {
                final server = new Server()
                server.get('/api/data', (Request request) => {
                    try {
                        final val = request.query('search')
                        Console.printLine(val)
                    }
                    catch (Error err) {
                        if (err) {
                            Console.printLine(err.message())
                        }
                    }
                    return Response.text('Request processed')
                })
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Java-style route handler failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Java-style route handler failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_server_tls_and_lifecycle_syntax_typecheck() {
    let source_code = r#"
        class App {
            start() {
                final server = new Server()
                server.tls('cert.pem', 'key.pem')
                server.start(8080)
                server.stop()
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Server TLS and lifecycle failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Server TLS and lifecycle failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_server_http_protocol_versions_syntax_typecheck() {
    let source_code = r#"
        class App {
            start() {
                final server = new Server()
                server.enableHttp2()
                server.enableHttp3(443)
                server.get('/protocol', (Request request) => {
                    Console.printLine(request.protocol())
                    Console.printLine(request.isHttp3())
                    return Response.ok('Protocol: ${request.protocol()}')
                })
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing HTTP versions failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking HTTP versions failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_json_to_object_getters_to_json() {
    let source_code = r#"
        class App {
            start() {
                final text = '{"name": "Lem", "age": 40}'
                final json = Json.toObject(text)
                Console.printLine(json.getString('name'))
                Console.printLine(json.getInt('age'))
                final s = json.toJson()
                Console.printLine(s.length() > 0)
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Json getters failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Json getters failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_json_to_object_error_handling() {
    let source_code = r#"
        
        class App {
            start() {
                try {
                    final data = Json.toObject('{invalid_json}')
        
                }
                catch (Error err) {
                    if (err is JsonParseError) {
                        Console.printLine(err.message())
                    }
                }
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Json parse error failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Json parse error failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_xml_create_element_text_tostring() {
    let source_code = r#"
        class App {
            start() {
                final doc = Xml.create('user')
                doc.root().element('name').text('Lem')
                doc.root().element('age').text('40')
                Console.printLine(doc.toString())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Xml create failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Xml create failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_xml_parse_child_navigation() {
    let source_code = r#"
        class App {
            start() {
                final text = '<user><name>Lem</name><age>40</age></user>'
                final doc = Xml.parse(text)
                final root = doc.root()
                Console.printLine(root.child('name').text())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing Xml parse child navigation failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking Xml parse child navigation failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_pure_ube_json_and_xml_record_mapping() {
    let source_code = r#"
        class App {
            start() {
                final jsonText = '{"restaurantID": "0603", "orderType": "DineIn"}'
                final json = Json.toObject(jsonText)
                Console.printLine(json.getString('restaurantID'))

                final xmlText = '<KitchenOrderScan><RestaurantID>0603</RestaurantID></KitchenOrderScan>'
                final xmlDoc = Xml.parse(xmlText)
                Console.printLine(xmlDoc.root().child('RestaurantID').text())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing pure Ube record mapping failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking pure Ube record mapping failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_pure_ube_partial_parse_and_strict_modes() {
    let source_code = r#"
        class App {
            start() {
                final partialJson = Json.partialParse('{"name": "Lem", "extra": 123}', JsonObject)
                Console.printLine(partialJson.getString('name'))
                final partialXml = Xml.partialParse('<user><name>Lem</name><extra>123</extra></user>', XmlDocument)
                Console.printLine(partialXml.root().child('name').text())
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing pure Ube partial parse failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking pure Ube partial parse failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_nullable_declaration_and_null_assignment_valid() {
    let source_code = r#"
        class User(string name = 'Guest')

        class App {
            start() {
                User? u1
                User? u2 = null
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing nullable declaration failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking nullable declaration failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_non_nullable_declaration_default_constructor_valid() {
    let source_code = r#"
        class User(string name = 'Guest')

        class App {
            start() {
                User u1
                User u2 = new User()
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing non-nullable declaration failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking non-nullable declaration failed: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_non_nullable_declaration_null_assignment_invalid() {
    let source_code = r#"
        class User(string name = 'Guest')

        class App {
            start() {
                User u = null
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();
    assert!(
        parser.diagnostics.is_empty(),
        "Parsing failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    let is_valid = checker.check_program(&program);
    assert!(
        !is_valid || !checker.diagnostics.is_empty(),
        "Expected assigning null to non-nullable type User to produce a diagnostic error"
    );
}

#[test]
fn test_e2e_return_inside_try_is_valid() {
    let source_code = r#"
        
        class App {
            int getValue() {
                try {
                    return 42
        
                }
                catch (Error err) {
                    Console.printLine(err.message())
                }
                return 0
            }
        
            start() {
                this.getValue()
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    let mut checker = TypeChecker::new();
    let is_valid = checker.check_program(&program);

    assert!(
        is_valid,
        "Return inside try must be valid: {:?}",
        checker.diagnostics
    );
}

#[test]
fn test_e2e_break_inside_try_cleans_up_loop_exit() {
    let source_code = r#"
        
        class App {
            start() {
                each (x in [1]) {
                    try {
                        Console.printLine('Before break')
                        break
                        Console.printLine('Unreachable after break')
        
                    }
                    finally {
                        Console.printLine('Exit cleanup runs on break')
                    }
                }
                Console.printLine('After try block')
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing break inside try failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking break inside try failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let _ir_program = builder.build_program(&program);

    assert!(
        builder.diagnostics.is_empty(),
        "IR building break inside try failed: {:?}",
        builder.diagnostics
    );
}

#[test]
fn test_e2e_for_else_empty_collection_executes_else() {
    let source_code = r#"
        class App {
            start() {
                final emptyItems = []
                each (item in emptyItems) {
                    Console.printLine('Loop body executed')
                } else {
                    Console.printLine('Else block executed for 0 iterations')
                }
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing for/else failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking for/else failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let _ir_program = builder.build_program(&program);

    assert!(
        builder.diagnostics.is_empty(),
        "IR building for/else failed: {:?}",
        builder.diagnostics
    );
}

#[test]
fn test_e2e_for_else_non_empty_collection_skips_else() {
    let source_code = r#"
        class App {
            start() {
                final items = [10, 20, 30]
                each (item in items) {
                    Console.printLine('Loop body item ${item}')
                } else {
                    Console.printLine('Else block should be skipped')
                }
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing for/else non-empty failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking for/else non-empty failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let _ir_program = builder.build_program(&program);

    assert!(
        builder.diagnostics.is_empty(),
        "IR building for/else non-empty failed: {:?}",
        builder.diagnostics
    );
}

#[test]
fn test_e2e_if_expression_with_braces_and_yield() {
    let source_code = r#"
        class App {
            start() {
                final score = 85
                final status = if (score >= 50) {
                    yield 'Passed'
                } else {
                    yield 'Failed'
                }
                Console.printLine('Status: ${status}')
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing if expression failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking if expression failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let _ir_program = builder.build_program(&program);

    assert!(
        builder.diagnostics.is_empty(),
        "IR building if expression failed: {:?}",
        builder.diagnostics
    );
}

#[test]
fn test_e2e_for_expression_comprehension_with_braces_and_yield() {
    let source_code = r#"
        class App {
            start() {
                final numbers = [1, 2, 3]
                final doubled = each (x in numbers) {
                    yield x * 2
                }
                Console.printLine('Doubled list length: ${doubled.length()}')
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing for expression comprehension failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking for expression comprehension failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let _ir_program = builder.build_program(&program);

    assert!(
        builder.diagnostics.is_empty(),
        "IR building for expression comprehension failed: {:?}",
        builder.diagnostics
    );
}

#[test]
fn test_e2e_full_expression_and_lambda_string_interpolation() {
    let source_code = r#"
        class App {
            start() {
                final a = 10
                final b = 20

                // Arithmetic & Binary Operations
                Console.printLine('Sum: ${a + b * 2}')

                // Immediately-Invoked Anonymous Function (Lambda)
                Console.printLine('Calculated: ${ { (x) => x * 21 }(2) }')

                // Expression evaluation inside interpolation
                Console.printLine('Status: ${if (a > 5) { yield `High` } else { yield `Low` }}')
            }
        }
    "#;

    let lexer = Lexer::new(source_code);
    let mut parser = Parser::new(lexer);
    let program = parser.parse_program();

    assert!(
        parser.diagnostics.is_empty(),
        "Parsing full expression string interpolation failed: {:?}",
        parser.diagnostics
    );

    let mut checker = TypeChecker::new();
    assert!(
        checker.check_program(&program),
        "Type checking full expression string interpolation failed: {:?}",
        checker.diagnostics
    );

    let mut builder = IrBuilder::new();
    let _ir_program = builder.build_program(&program);

    assert!(
        builder.diagnostics.is_empty(),
        "IR building full expression string interpolation failed: {:?}",
        builder.diagnostics
    );
}
