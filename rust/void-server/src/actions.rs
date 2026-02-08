use void_proto::instruction::Instruction;

pub trait GameActions {
    type Error;

    fn execute_command(
        &mut self,
        _command: String,
        _automatic: bool,
        _tab: bool,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn enter_string(&mut self, _value: String) -> Result<(), Self::Error> {
        Ok(())
    }

    fn enter_int(&mut self, _value: i32) -> Result<(), Self::Error> {
        Ok(())
    }

    fn friend_add(&mut self, _name: String) -> Result<(), Self::Error> {
        Ok(())
    }

    fn friend_delete(&mut self, _name: String) -> Result<(), Self::Error> {
        Ok(())
    }

    fn ignore_add(&mut self, _name: String) -> Result<(), Self::Error> {
        Ok(())
    }

    fn ignore_delete(&mut self, _name: String) -> Result<(), Self::Error> {
        Ok(())
    }

    fn unhandled(&mut self, _instruction: Instruction) -> Result<(), Self::Error> {
        Ok(())
    }
}

pub fn apply_instruction<A: GameActions>(
    actions: &mut A,
    instruction: Instruction,
) -> Result<(), A::Error> {
    match instruction {
        Instruction::ExecuteCommand {
            command,
            automatic,
            tab,
        } => actions.execute_command(command, automatic, tab),
        Instruction::EnterString(value) => actions.enter_string(value),
        Instruction::EnterInt(value) => actions.enter_int(value),
        Instruction::FriendAdd(name) => actions.friend_add(name),
        Instruction::FriendDelete(name) => actions.friend_delete(name),
        Instruction::IgnoreAdd(name) => actions.ignore_add(name),
        Instruction::IgnoreDelete(name) => actions.ignore_delete(name),
        other => actions.unhandled(other),
    }
}

#[derive(Debug, Default)]
pub struct StdoutActions;

impl GameActions for StdoutActions {
    type Error = std::convert::Infallible;

    fn execute_command(
        &mut self,
        command: String,
        automatic: bool,
        tab: bool,
    ) -> Result<(), Self::Error> {
        println!("ExecuteCommand {{ command={command:?}, automatic={automatic}, tab={tab} }}");
        Ok(())
    }

    fn enter_string(&mut self, value: String) -> Result<(), Self::Error> {
        println!("EnterString({value:?})");
        Ok(())
    }

    fn enter_int(&mut self, value: i32) -> Result<(), Self::Error> {
        println!("EnterInt({value})");
        Ok(())
    }

    fn friend_add(&mut self, name: String) -> Result<(), Self::Error> {
        println!("FriendAdd({name:?})");
        Ok(())
    }

    fn friend_delete(&mut self, name: String) -> Result<(), Self::Error> {
        println!("FriendDelete({name:?})");
        Ok(())
    }

    fn ignore_add(&mut self, name: String) -> Result<(), Self::Error> {
        println!("IgnoreAdd({name:?})");
        Ok(())
    }

    fn ignore_delete(&mut self, name: String) -> Result<(), Self::Error> {
        println!("IgnoreDelete({name:?})");
        Ok(())
    }

    fn unhandled(&mut self, instruction: Instruction) -> Result<(), Self::Error> {
        println!("Unhandled: {instruction:?}");
        Ok(())
    }
}
