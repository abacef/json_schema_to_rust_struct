use api_models_generator::generate_api_models;

generate_api_models!("schema.json");

fn main() {
    // valid user
    let user1 = User::new(
        "aaron@junq.space".to_string(),
        "asecretpassword".to_string(),
        "aaron".to_string(),
    );

    if user1.is_err() {
        panic!("user1 is valid it should not have an issue creating")
    }

    // invalid user because m is less than 3 characters
    let user2 = User::new(
        "aaron@junq.space".to_string(),
        "asecretpassword".to_string(),
        "m".to_string(),
    );

    if user2.is_ok() {
        panic!("user2 should fail to create because it is not valid")
    } else {
        println!("{}", user2.err().unwrap())
    }

    // valid user request object
    let user_request_result = CreateUserRequest::new(user1.unwrap());
    if user_request_result.is_err() {
        panic!("user_request is valid it should not have an issue creating")
    }
    let user_request = user_request_result.unwrap();
    println!("{}", serde_json::to_string_pretty(&user_request).unwrap());

    // invalid list because it is too long
    let serialized_usernames_response = "{
    \"usernames\": [
        \"abc\", 
        \"def\", 
        \"ghi\", 
        \"jkl\", 
        \"mno\", 
        \"pqr\"]
    }";
    let usernames_response: ListUsernamesResponse =
        serde_json::from_str(&serialized_usernames_response).unwrap();
    let usernames_validation = usernames_response.validate();
    if usernames_validation.is_ok() {
        panic!(
            "usernames should fail to validate because 6 items in the array is longer than the mandated 6"
        )
    } else {
        println!("Validation succeeded to catch the 6 items instead of the required 5!")
    }
}
